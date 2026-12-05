// Unverified in v1 (no macOS/Xcode build environment; see docs/SPEC.md §7).
// iOS AVPlayer + MPNowPlayingInfoCenter + MPRemoteCommandCenter plugin for Spotibai.
// Requires UIBackgroundModes = ["audio"] in the host app Info.plist.

import AVFoundation
import Foundation
import MediaPlayer
import Tauri
import UIKit

private struct RegisterListenerArgs: Decodable {
  let channel: Channel
}

private struct LoadAndPlayArgs: Decodable {
  let url: String
  let videoId: String?
  let title: String?
  let artist: String?
  let album: String?
  let artworkUrl: String?
  let durationMs: Int64?
  let startPositionMs: Int64?
  let headers: [String: String]?
  let hasNext: Bool?
  let hasPrevious: Bool?
  let evictCache: Bool?
}

private struct SeekArgs: Decodable {
  let positionMs: Int64
}

private struct NavigationArgs: Decodable {
  let hasNext: Bool
  let hasPrevious: Bool
}

class PlayerPlugin: Plugin {
  private let player = AVPlayer()
  private var eventChannel: Channel?
  private var currentVideoId: String?
  private var currentTitle: String?
  private var currentArtist: String?
  private var currentAlbum: String?
  private var currentArtwork: MPMediaItemArtwork?
  private var lastError: String?

  private var timeObserver: Any?
  private var statusObservation: NSKeyValueObservation?
  private var timeControlObservation: NSKeyValueObservation?
  private var endObserver: NSObjectProtocol?
  private var failObserver: NSObjectProtocol?
  private var artworkTask: URLSessionDataTask?
  private var remoteCommandsConfigured = false

  deinit {
    cleanupItemObservers()
    if let observer = timeObserver {
      player.removeTimeObserver(observer)
    }
  }

  private func configureAudioSession() {
    let session = AVAudioSession.sharedInstance()
    do {
      try session.setCategory(.playback, mode: .default)
      try session.setActive(true)
    } catch {
      lastError = "AVAudioSession error: \(error.localizedDescription)"
    }
  }

  private func configureRemoteCommandsIfNeeded() {
    guard !remoteCommandsConfigured else { return }
    remoteCommandsConfigured = true
    let center = MPRemoteCommandCenter.shared()

    center.playCommand.isEnabled = true
    center.playCommand.addTarget { [weak self] _ in
      self?.player.play()
      self?.emitState()
      return .success
    }

    center.pauseCommand.isEnabled = true
    center.pauseCommand.addTarget { [weak self] _ in
      self?.player.pause()
      self?.emitState()
      return .success
    }

    center.togglePlayPauseCommand.isEnabled = true
    center.togglePlayPauseCommand.addTarget { [weak self] _ in
      guard let self = self else { return .commandFailed }
      if self.player.timeControlStatus == .playing {
        self.player.pause()
      } else {
        self.player.play()
      }
      self.emitState()
      return .success
    }

    center.nextTrackCommand.addTarget { [weak self] _ in
      self?.emitRemoteCommand("next")
      return .success
    }

    center.previousTrackCommand.addTarget { [weak self] _ in
      self?.emitRemoteCommand("previous")
      return .success
    }

    center.changePlaybackPositionCommand.isEnabled = true
    center.changePlaybackPositionCommand.addTarget { [weak self] event in
      guard let self = self,
        let posEvent = event as? MPChangePlaybackPositionCommandEvent
      else {
        return .commandFailed
      }
      let cm = CMTime(seconds: max(0, posEvent.positionTime), preferredTimescale: 1000)
      self.player.seek(to: cm) { [weak self] _ in
        self?.updateNowPlayingInfo()
        self?.emitState()
      }
      return .success
    }
  }

  private func ensureObservers() {
    if timeControlObservation == nil {
      timeControlObservation = player.observe(\.timeControlStatus, options: [.new]) {
        [weak self] _, _ in
        DispatchQueue.main.async {
          self?.updateNowPlayingInfo()
          self?.emitState()
        }
      }
    }
    if timeObserver == nil {
      let interval = CMTime(seconds: 1.0, preferredTimescale: 10)
      timeObserver = player.addPeriodicTimeObserver(forInterval: interval, queue: .main) {
        [weak self] _ in
        guard let self = self, self.player.timeControlStatus == .playing else { return }
        self.updateNowPlayingInfo()
        self.emitState()
      }
    }
  }

  private func cleanupItemObservers() {
    statusObservation?.invalidate()
    statusObservation = nil
    if let obs = endObserver {
      NotificationCenter.default.removeObserver(obs)
      endObserver = nil
    }
    if let obs = failObserver {
      NotificationCenter.default.removeObserver(obs)
      failObserver = nil
    }
  }

  private func currentPositionMs() -> Int64 {
    let sec = CMTimeGetSeconds(player.currentTime())
    guard sec.isFinite && sec > 0 else { return 0 }
    return Int64(sec * 1000.0)
  }

  private func currentDurationMs() -> Int64 {
    guard let item = player.currentItem else { return 0 }
    let sec = CMTimeGetSeconds(item.duration)
    guard sec.isFinite && sec > 0 else { return 0 }
    return Int64(sec * 1000.0)
  }

  private func playbackStateString() -> String {
    guard let item = player.currentItem else { return "IDLE" }
    if item.status == .failed { return "IDLE" }
    switch player.timeControlStatus {
    case .waitingToPlayAtSpecifiedRate:
      return "BUFFERING"
    case .playing, .paused:
      return item.status == .readyToPlay ? "READY" : "BUFFERING"
    @unknown default:
      return "IDLE"
    }
  }

  private func statusPayload() -> JsonObject {
    var payload: JsonObject = [
      "isPlaying": player.timeControlStatus == .playing,
      "playbackState": playbackStateString(),
      "positionMs": currentPositionMs(),
      "durationMs": currentDurationMs(),
    ]
    if let videoId = currentVideoId { payload["videoId"] = videoId }
    if let title = currentTitle { payload["title"] = title }
    if let error = lastError { payload["error"] = error }
    return payload
  }

  private func emitState() {
    var payload: JsonObject = [
      "type": "state",
      "isPlaying": player.timeControlStatus == .playing,
      "playbackState": playbackStateString(),
      "positionMs": currentPositionMs(),
      "durationMs": currentDurationMs(),
    ]
    if let videoId = currentVideoId { payload["videoId"] = videoId }
    eventChannel?.send(payload)
  }

  private func emitRemoteCommand(_ cmd: String) {
    eventChannel?.send([
      "type": "remoteCommand",
      "command": cmd,
    ])
  }

  private func emitError(_ error: Error?) {
    let nsErr = error as NSError?
    let message = nsErr?.localizedDescription ?? "Unknown AVPlayer error"
    lastError = message
    var payload: JsonObject = [
      "type": "error",
      "code": nsErr?.domain ?? "AVPLAYER_ERROR",
      "message": message,
    ]
    if let videoId = currentVideoId { payload["videoId"] = videoId }
    if let status = extractHttpStatus(nsErr) { payload["httpStatus"] = status }
    eventChannel?.send(payload)
    emitState()
  }

  private func extractHttpStatus(_ error: NSError?) -> Int? {
    guard let error = error else { return nil }
    if error.domain == NSURLErrorDomain, (400...599).contains(error.code) {
      return error.code
    }
    if let underlying = error.userInfo[NSUnderlyingErrorKey] as? NSError {
      return extractHttpStatus(underlying)
    }
    return nil
  }

  private func updateNowPlayingInfo() {
    var info: [String: Any] = [
      MPMediaItemPropertyTitle: currentTitle ?? "Spotibai Track",
      MPMediaItemPropertyArtist: currentArtist ?? "Spotibai",
      MPNowPlayingInfoPropertyElapsedPlaybackTime: Double(currentPositionMs()) / 1000.0,
      MPNowPlayingInfoPropertyPlaybackRate: player.timeControlStatus == .playing ? 1.0 : 0.0,
    ]
    if let album = currentAlbum, !album.isEmpty {
      info[MPMediaItemPropertyAlbumTitle] = album
    }
    let durMs = currentDurationMs()
    if durMs > 0 {
      info[MPMediaItemPropertyPlaybackDuration] = Double(durMs) / 1000.0
    }
    if let artwork = currentArtwork {
      info[MPMediaItemPropertyArtwork] = artwork
    }
    MPNowPlayingInfoCenter.default().nowPlayingInfo = info
  }

  private func fetchArtwork(urlString: String?) {
    artworkTask?.cancel()
    currentArtwork = nil
    guard let urlString = urlString, let url = URL(string: urlString) else { return }
    artworkTask = URLSession.shared.dataTask(with: url) { [weak self] data, _, _ in
      guard let data = data, let image = UIImage(data: data) else { return }
      let artwork = MPMediaItemArtwork(boundsSize: image.size) { _ in image }
      DispatchQueue.main.async {
        self?.currentArtwork = artwork
        self?.updateNowPlayingInfo()
      }
    }
    artworkTask?.resume()
  }

  @objc public func setEventChannel(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(RegisterListenerArgs.self)
    eventChannel = args.channel
    invoke.resolve([:])
  }

  @objc public func loadAndPlay(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(LoadAndPlayArgs.self)
    guard let url = URL(string: args.url) else {
      invoke.reject("invalid stream URL")
      return
    }

    DispatchQueue.main.async { [weak self] in
      guard let self = self else { return }
      self.configureAudioSession()
      self.configureRemoteCommandsIfNeeded()
      self.ensureObservers()
      self.cleanupItemObservers()

      self.lastError = nil
      self.currentVideoId = args.videoId
      self.currentTitle = args.title
      self.currentArtist = args.artist
      self.currentAlbum = args.album

      let center = MPRemoteCommandCenter.shared()
      center.nextTrackCommand.isEnabled = args.hasNext ?? false
      center.previousTrackCommand.isEnabled = args.hasPrevious ?? false

      var options: [String: Any] = [:]
      if let headers = args.headers, !headers.isEmpty {
        options["AVURLAssetHTTPHeaderFieldsKey"] = headers
      }
      let asset = AVURLAsset(url: url, options: options)
      let item = AVPlayerItem(asset: asset)

      self.statusObservation = item.observe(\.status, options: [.new]) { [weak self] observed, _ in
        DispatchQueue.main.async {
          if observed.status == .failed {
            self?.emitError(observed.error)
          } else if observed.status == .readyToPlay {
            self?.lastError = nil
            self?.updateNowPlayingInfo()
            self?.emitState()
          }
        }
      }

      self.endObserver = NotificationCenter.default.addObserver(
        forName: .AVPlayerItemDidPlayToEndTime,
        object: item,
        queue: .main
      ) { [weak self] _ in
        var payload: JsonObject = ["type": "ended"]
        if let videoId = self?.currentVideoId { payload["videoId"] = videoId }
        self?.eventChannel?.send(payload)
      }

      self.failObserver = NotificationCenter.default.addObserver(
        forName: .AVPlayerItemFailedToPlayToEndTime,
        object: item,
        queue: .main
      ) { [weak self] note in
        let err = note.userInfo?[AVPlayerItemFailedToPlayToEndTimeErrorKey] as? Error
        self?.emitError(err)
      }

      self.player.replaceCurrentItem(with: item)
      if let startMs = args.startPositionMs, startMs > 0 {
        let cm = CMTime(seconds: Double(startMs) / 1000.0, preferredTimescale: 1000)
        self.player.seek(to: cm)
      }
      self.player.play()
      self.fetchArtwork(urlString: args.artworkUrl)
      self.updateNowPlayingInfo()
      self.emitState()
      invoke.resolve(self.statusPayload())
    }
  }

  @objc public func pause(_ invoke: Invoke) {
    DispatchQueue.main.async { [weak self] in
      guard let self = self else { return }
      self.player.pause()
      self.updateNowPlayingInfo()
      self.emitState()
      invoke.resolve(self.statusPayload())
    }
  }

  @objc public func resume(_ invoke: Invoke) {
    DispatchQueue.main.async { [weak self] in
      guard let self = self else { return }
      self.player.play()
      self.updateNowPlayingInfo()
      self.emitState()
      invoke.resolve(self.statusPayload())
    }
  }

  @objc public func seek(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SeekArgs.self)
    DispatchQueue.main.async { [weak self] in
      guard let self = self else { return }
      let cm = CMTime(seconds: Double(max(0, args.positionMs)) / 1000.0, preferredTimescale: 1000)
      self.player.seek(to: cm) { _ in
        self.updateNowPlayingInfo()
        self.emitState()
        invoke.resolve(self.statusPayload())
      }
    }
  }

  @objc public func stop(_ invoke: Invoke) {
    DispatchQueue.main.async { [weak self] in
      guard let self = self else { return }
      self.player.pause()
      self.player.replaceCurrentItem(with: nil)
      MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
      self.emitState()
      invoke.resolve(self.statusPayload())
    }
  }

  @objc public func status(_ invoke: Invoke) {
    DispatchQueue.main.async { [weak self] in
      guard let self = self else { return }
      invoke.resolve(self.statusPayload())
    }
  }

  @objc public func setNavigation(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(NavigationArgs.self)
    DispatchQueue.main.async {
      let center = MPRemoteCommandCenter.shared()
      center.nextTrackCommand.isEnabled = args.hasNext
      center.previousTrackCommand.isEnabled = args.hasPrevious
      invoke.resolve([:])
    }
  }
}

@_cdecl("init_plugin_spotibai_player")
public func initPlugin() -> Plugin {
  return PlayerPlugin()
}
