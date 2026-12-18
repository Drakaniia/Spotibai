package com.spotibai.player

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.ForwardingPlayer
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.database.StandaloneDatabaseProvider
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.datasource.HttpDataSource
import androidx.media3.datasource.cache.CacheDataSource
import androidx.media3.datasource.cache.LeastRecentlyUsedCacheEvictor
import androidx.media3.datasource.cache.SimpleCache
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.audio.AudioSink
import androidx.media3.exoplayer.audio.DefaultAudioSink
import androidx.media3.exoplayer.audio.TeeAudioProcessor
import java.nio.ByteBuffer
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import app.tauri.plugin.Channel
import app.tauri.plugin.JSObject
import java.io.File
import java.util.concurrent.CopyOnWriteArraySet

@OptIn(UnstableApi::class)
private object SpotibaiAudioCache {
    private const val MAX_CACHE_BYTES = 100L * 1024L * 1024L
    @Volatile
    private var cache: SimpleCache? = null

    fun get(context: Context): SimpleCache {
        return cache ?: synchronized(this) {
            cache ?: run {
                val dir = File(context.applicationContext.cacheDir, "media3_audio_cache")
                val db = StandaloneDatabaseProvider(context.applicationContext)
                SimpleCache(dir, LeastRecentlyUsedCacheEvictor(MAX_CACHE_BYTES), db).also {
                    cache = it
                }
            }
        }
    }
}

/**
 * Exposes Rust-owned queue next/previous controls to Media3's MediaSession (lock screen,
 * notification shade, and Bluetooth AVRCP) even though ExoPlayer holds a single active MediaItem.
 */
@OptIn(UnstableApi::class)
private class SpotibaiForwardingPlayer(
    player: Player,
    private val onRemoteCommand: (String) -> Unit,
) : ForwardingPlayer(player) {
    @Volatile
    var hasNextTrack: Boolean = false
    @Volatile
    var hasPreviousTrack: Boolean = false

    private val trackedListeners = CopyOnWriteArraySet<Player.Listener>()

    override fun addListener(listener: Player.Listener) {
        trackedListeners.add(listener)
        super.addListener(listener)
    }

    override fun removeListener(listener: Player.Listener) {
        trackedListeners.remove(listener)
        super.removeListener(listener)
    }

    fun updateNavigation(hasNext: Boolean, hasPrevious: Boolean) {
        if (hasNextTrack == hasNext && hasPreviousTrack == hasPrevious) return
        hasNextTrack = hasNext
        hasPreviousTrack = hasPrevious
        val cmds = availableCommands
        for (l in trackedListeners) {
            l.onAvailableCommandsChanged(cmds)
        }
    }

    override fun getAvailableCommands(): Player.Commands {
        val builder = super.getAvailableCommands().buildUpon()
        if (hasNextTrack) {
            builder.add(COMMAND_SEEK_TO_NEXT)
            builder.add(COMMAND_SEEK_TO_NEXT_MEDIA_ITEM)
        } else {
            builder.remove(COMMAND_SEEK_TO_NEXT)
            builder.remove(COMMAND_SEEK_TO_NEXT_MEDIA_ITEM)
        }
        if (hasPreviousTrack) {
            builder.add(COMMAND_SEEK_TO_PREVIOUS)
            builder.add(COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM)
        } else {
            builder.remove(COMMAND_SEEK_TO_PREVIOUS)
            builder.remove(COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM)
        }
        return builder.build()
    }

    override fun isCommandAvailable(command: Int): Boolean {
        return when (command) {
            COMMAND_SEEK_TO_NEXT, COMMAND_SEEK_TO_NEXT_MEDIA_ITEM -> hasNextTrack
            COMMAND_SEEK_TO_PREVIOUS, COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM -> hasPreviousTrack
            else -> super.isCommandAvailable(command)
        }
    }

    override fun hasNextMediaItem(): Boolean = hasNextTrack

    override fun hasPreviousMediaItem(): Boolean = hasPreviousTrack

    override fun seekToNext() {
        onRemoteCommand("next")
    }

    override fun seekToNextMediaItem() {
        onRemoteCommand("next")
    }

    override fun seekToPrevious() {
        onRemoteCommand("previous")
    }

    override fun seekToPreviousMediaItem() {
        onRemoteCommand("previous")
    }
}

@OptIn(UnstableApi::class)
class SpotibaiPlaybackService : MediaSessionService() {
    private val mainHandler = Handler(Looper.getMainLooper())
    private var mediaSession: MediaSession? = null
    // Two players so a crossfade can fade the old song out while the next fades in.
    // `exoPlayer` is the active one: it owns the session, audio focus and the levels tap.
    private val players = ArrayList<ExoPlayer>(2)
    private val forwarders = ArrayList<SpotibaiForwardingPlayer>(2)
    private lateinit var exoPlayer: ExoPlayer
    private lateinit var forwardingPlayer: SpotibaiForwardingPlayer
    private lateinit var httpFactory: DefaultHttpDataSource.Factory
    private lateinit var audioCache: SimpleCache
    private lateinit var audioAttrs: AudioAttributes

    @Volatile
    private var activeIndex = 0
    private var fadeFrom: ExoPlayer? = null
    private var fadeStartMs = 0L
    private var fadeMs = 0L

    private val fadeTicker = object : Runnable {
        override fun run() {
            val from = fadeFrom ?: return
            val t = ((SystemClock.uptimeMillis() - fadeStartMs).toFloat() / fadeMs).coerceIn(0f, 1f)
            if (t >= 1f) {
                finishCrossfade()
                return
            }
            // Equal-power curves keep loudness steady through the blend.
            from.volume = cos(t * PI / 2).toFloat()
            exoPlayer.volume = sin(t * PI / 2).toFloat()
            mainHandler.postDelayed(this, 50L)
        }
    }

    @Volatile
    var lastError: String? = null
    @Volatile
    var currentVideoId: String? = null

    private val positionTicker = object : Runnable {
        override fun run() {
            if (::exoPlayer.isInitialized && exoPlayer.isPlaying) {
                emitState()
                mainHandler.postDelayed(this, 1000L)
            }
        }
    }

    override fun onCreate() {
        super.onCreate()
        instance = this

        httpFactory = DefaultHttpDataSource.Factory()
            .setAllowCrossProtocolRedirects(true)
            .setConnectTimeoutMs(15_000)
            .setReadTimeoutMs(20_000)

        audioCache = SpotibaiAudioCache.get(applicationContext)
        val cacheDataSourceFactory = CacheDataSource.Factory()
            .setCache(audioCache)
            .setUpstreamDataSourceFactory(httpFactory)
            .setFlags(CacheDataSource.FLAG_IGNORE_CACHE_ON_ERROR)

        audioAttrs = AudioAttributes.Builder()
            .setUsage(C.USAGE_MEDIA)
            .setContentType(C.AUDIO_CONTENT_TYPE_MUSIC)
            .build()

        for (index in 0..1) {
            val player = buildPlayer(index, cacheDataSourceFactory)
            players.add(player)
            forwarders.add(
                SpotibaiForwardingPlayer(player) { cmd ->
                    Log.i(TAG, "Remote media command: $cmd")
                    emitEvent(
                        JSObject().apply {
                            put("type", "remoteCommand")
                            put("command", cmd)
                        }
                    )
                }
            )
        }
        exoPlayer = players[0]
        forwardingPlayer = forwarders[0]

        val sessionBuilder = MediaSession.Builder(this, forwardingPlayer)
        packageManager.getLaunchIntentForPackage(packageName)?.let { launchIntent ->
            launchIntent.flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            val pi = PendingIntent.getActivity(
                this,
                0,
                launchIntent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            sessionBuilder.setSessionActivity(pi)
        }
        mediaSession = sessionBuilder.build()
    }

    private fun buildPlayer(index: Int, cacheDataSourceFactory: CacheDataSource.Factory): ExoPlayer {
        val renderersFactory = object : DefaultRenderersFactory(this) {
            override fun buildAudioSink(
                context: Context,
                enableFloatOutput: Boolean,
                enableAudioTrackPlaybackParams: Boolean,
            ): AudioSink {
                return DefaultAudioSink.Builder(context)
                    .setAudioProcessors(arrayOf(TeeAudioProcessor(GatedLevelsTap { activeIndex == index })))
                    .setEnableFloatOutput(enableFloatOutput)
                    .setEnableAudioTrackPlaybackParams(enableAudioTrackPlaybackParams)
                    .build()
            }
        }

        val player = ExoPlayer.Builder(this, renderersFactory)
            .setMediaSourceFactory(DefaultMediaSourceFactory(cacheDataSourceFactory))
            .setAudioAttributes(audioAttrs, index == 0)
            .setHandleAudioBecomingNoisy(true)
            .setWakeMode(C.WAKE_MODE_NETWORK)
            .build()

        player.addListener(object : Player.Listener {
            override fun onPlayerError(error: PlaybackException) {
                if (player !== exoPlayer) return
                var httpStatus: Int? = null
                var cause: Throwable? = error.cause
                while (cause != null) {
                    if (cause is HttpDataSource.InvalidResponseCodeException) {
                        httpStatus = cause.responseCode
                        break
                    }
                    cause = cause.cause
                }
                val msg = error.message ?: error.errorCodeName
                lastError = "${error.errorCodeName}: $msg"
                Log.w(TAG, "Playback error videoId=$currentVideoId status=$httpStatus $lastError")
                emitEvent(
                    JSObject().apply {
                        put("type", "error")
                        put("videoId", currentVideoId)
                        if (httpStatus != null) put("httpStatus", httpStatus)
                        put("code", error.errorCodeName)
                        put("message", msg)
                    }
                )
                emitState()
            }

            override fun onPlaybackStateChanged(playbackState: Int) {
                if (player !== exoPlayer) return
                if (playbackState == Player.STATE_READY) {
                    lastError = null
                }
                emitState()
                if (playbackState == Player.STATE_ENDED) {
                    mainHandler.removeCallbacks(positionTicker)
                    emitEvent(
                        JSObject().apply {
                            put("type", "ended")
                            put("videoId", currentVideoId)
                        }
                    )
                }
            }

            override fun onIsPlayingChanged(isPlaying: Boolean) {
                if (player !== exoPlayer) return
                emitState()
                mainHandler.removeCallbacks(positionTicker)
                if (isPlaying) {
                    mainHandler.postDelayed(positionTicker, 1000L)
                }
            }

            override fun onPositionDiscontinuity(
                oldPosition: Player.PositionInfo,
                newPosition: Player.PositionInfo,
                reason: Int,
            ) {
                if (player !== exoPlayer) return
                AudioLevelsTap.notePosition(newPosition.positionMs)
                emitState()
            }

            override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
                if (player !== exoPlayer) return
                AudioLevelsTap.notePosition(exoPlayer.currentPosition.coerceAtLeast(0L))
            }
        })
        return player
    }

    fun loadAndPlay(
        url: String,
        videoId: String?,
        title: String?,
        artist: String?,
        album: String?,
        artworkUrl: String?,
        startPositionMs: Long?,
        headers: Map<String, String>,
        hasNext: Boolean,
        hasPrevious: Boolean,
        evictCache: Boolean,
        crossfadeMs: Long?,
    ) {
        if (mediaSession == null) return
        // Stream lookup may have eaten into the window, so fade over what is left of the old song.
        val old = exoPlayer
        val left = if (old.duration == C.TIME_UNSET) 0L else old.duration - old.currentPosition
        val fade = if (crossfadeMs != null && crossfadeMs > 0 && old.isPlaying) minOf(crossfadeMs, left) else 0L
        finishCrossfade()
        if (fade > 0) {
            swapTo(1 - activeIndex)
            fadeFrom = old
            fadeStartMs = SystemClock.uptimeMillis()
            fadeMs = fade
            exoPlayer.volume = 0f
            mainHandler.post(fadeTicker)
        }
        lastError = null
        currentVideoId = videoId

        if (evictCache && !videoId.isNullOrBlank()) {
            try {
                audioCache.removeResource(videoId)
            } catch (t: Throwable) {
                Log.w(TAG, "Cache evict ignored for $videoId: ${t.message}")
            }
        }

        val safeHeaders = headers.toMutableMap()
        val ua = safeHeaders.remove("User-Agent") ?: safeHeaders.remove("user-agent")
        if (ua != null) {
            httpFactory.setUserAgent(ua)
        }
        httpFactory.setDefaultRequestProperties(safeHeaders)

        val metaBuilder = MediaMetadata.Builder()
            .setTitle(title ?: "Spotibai Track")
            .setArtist(artist ?: "Spotibai")
        if (!album.isNullOrBlank()) {
            metaBuilder.setAlbumTitle(album)
        }
        if (!artworkUrl.isNullOrBlank()) {
            metaBuilder.setArtworkUri(Uri.parse(artworkUrl))
        }

        val itemBuilder = MediaItem.Builder()
            .setUri(url)
            .setMediaMetadata(metaBuilder.build())
        if (!videoId.isNullOrBlank()) {
            itemBuilder.setMediaId(videoId)
            itemBuilder.setCustomCacheKey(videoId)
        }

        forwardingPlayer.updateNavigation(hasNext, hasPrevious)
        val item = itemBuilder.build()
        AudioLevelsTap.notePosition(startPositionMs ?: 0L)
        if (startPositionMs != null && startPositionMs > 0L) {
            exoPlayer.setMediaItem(item, startPositionMs)
        } else {
            exoPlayer.setMediaItem(item)
        }
        exoPlayer.prepare()
        exoPlayer.play()
        emitState()
    }

    /** Makes the other player active; the old one keeps playing without audio focus until the fade ends. */
    private fun swapTo(index: Int) {
        exoPlayer.setAudioAttributes(audioAttrs, false)
        mainHandler.removeCallbacks(positionTicker)
        activeIndex = index
        exoPlayer = players[index]
        forwardingPlayer = forwarders[index]
        exoPlayer.setAudioAttributes(audioAttrs, true)
        mediaSession?.setPlayer(forwardingPlayer)
    }

    /** Ends any running crossfade at once: the old song stops, the new one gets full volume. */
    fun finishCrossfade() {
        mainHandler.removeCallbacks(fadeTicker)
        val from = fadeFrom ?: return
        fadeFrom = null
        from.stop()
        from.clearMediaItems()
        from.volume = 1f
        exoPlayer.volume = 1f
    }

    fun seekTo(positionMs: Long) {
        if (!::exoPlayer.isInitialized) return
        finishCrossfade()
        val target = positionMs.coerceAtLeast(0L)
        AudioLevelsTap.notePosition(target)
        exoPlayer.seekTo(target)
        emitState()
    }

    fun setNavigation(hasNext: Boolean, hasPrevious: Boolean) {
        if (::forwardingPlayer.isInitialized) {
            forwardingPlayer.updateNavigation(hasNext, hasPrevious)
        }
    }

    fun player(): Player? = mediaSession?.player

    private fun emitState() {
        if (!::exoPlayer.isInitialized) return
        val stateName = when (exoPlayer.playbackState) {
            Player.STATE_IDLE -> "IDLE"
            Player.STATE_BUFFERING -> "BUFFERING"
            Player.STATE_READY -> "READY"
            Player.STATE_ENDED -> "ENDED"
            else -> "IDLE"
        }
        emitEvent(
            JSObject().apply {
                put("type", "state")
                put("isPlaying", exoPlayer.isPlaying)
                put("playbackState", stateName)
                put("positionMs", exoPlayer.currentPosition.coerceAtLeast(0L))
                put("durationMs", exoPlayer.duration.coerceAtLeast(0L))
                put("videoId", currentVideoId)
            }
        )
    }

    private fun emitEvent(obj: JSObject) {
        try {
            eventChannel?.send(obj)
        } catch (t: Throwable) {
            Log.w(TAG, "Failed to send player event: ${t.message}")
        }
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? = mediaSession

    override fun onTaskRemoved(rootIntent: Intent?) {
        val player = mediaSession?.player
        if (player == null || !player.playWhenReady || player.mediaItemCount == 0) {
            stopSelf()
        }
    }

    override fun onDestroy() {
        mainHandler.removeCallbacks(positionTicker)
        mainHandler.removeCallbacks(fadeTicker)
        mediaSession?.run {
            players.forEach { it.release() }
            release()
        }
        mediaSession = null
        if (instance === this) instance = null
        super.onDestroy()
    }

    companion object {
        private const val TAG = "SpotibaiPlayback"

        @Volatile
        var instance: SpotibaiPlaybackService? = null

        @Volatile
        var eventChannel: Channel? = null
    }
}

/** Feeds the shared levels tap only while its player is the active one, so a crossfade's outgoing song is not mixed in. */
@OptIn(UnstableApi::class)
private class GatedLevelsTap(private val active: () -> Boolean) : TeeAudioProcessor.AudioBufferSink {
    override fun flush(sampleRateHz: Int, channelCount: Int, encoding: Int) {
        if (active()) AudioLevelsTap.flush(sampleRateHz, channelCount, encoding)
    }

    override fun handleBuffer(buffer: ByteBuffer) {
        if (active()) AudioLevelsTap.handleBuffer(buffer)
    }
}
