package com.spotibai.player

import android.Manifest
import android.app.Activity
import android.content.ComponentName
import android.content.pm.PackageManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.media3.common.Player
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import org.json.JSONArray
import com.google.common.util.concurrent.ListenableFuture

@InvokeArg
class RegisterListenerArgs {
    lateinit var channel: Channel
}

@InvokeArg
class LoadAndPlayArgs {
    var url: String = ""
    var videoId: String? = null
    var title: String? = null
    var artist: String? = null
    var album: String? = null
    var artworkUrl: String? = null
    var durationMs: Long? = null
    var startPositionMs: Long? = null
    var headers: Map<String, String> = emptyMap()
    var hasNext: Boolean = false
    var hasPrevious: Boolean = false
    var evictCache: Boolean = false
    var crossfadeMs: Long? = null
}

@InvokeArg
class SeekArgs {
    var positionMs: Long = 0L
}

@InvokeArg
class NavigationArgs {
    var hasNext: Boolean = false
    var hasPrevious: Boolean = false
}

@TauriPlugin
class PlayerPlugin(private val activity: Activity) : Plugin(activity) {
    private val mainHandler = Handler(Looper.getMainLooper())
    private var controllerFuture: ListenableFuture<MediaController>? = null
    private var controller: MediaController? = null
    private var askedNotificationPermission = false

    private fun maybeRequestNotificationPermission() {
        if (askedNotificationPermission || Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
        askedNotificationPermission = true
        if (ContextCompat.checkSelfPermission(activity, Manifest.permission.POST_NOTIFICATIONS)
            != PackageManager.PERMISSION_GRANTED
        ) {
            ActivityCompat.requestPermissions(
                activity,
                arrayOf(Manifest.permission.POST_NOTIFICATIONS),
                1001,
            )
        }
    }

    private fun ensureController(onReady: (MediaController) -> Unit, onError: (Throwable) -> Unit) {
        val existing = controller
        if (existing != null && existing.isConnected) {
            onReady(existing)
            return
        }
        val appCtx = activity.applicationContext
        val token = SessionToken(appCtx, ComponentName(appCtx, SpotibaiPlaybackService::class.java))
        val future = MediaController.Builder(appCtx, token).buildAsync()
        controllerFuture = future
        future.addListener({
            try {
                val ctrl = future.get()
                controller = ctrl
                onReady(ctrl)
            } catch (t: Throwable) {
                onError(t)
            }
        }, ContextCompat.getMainExecutor(appCtx))
    }

    private fun statusObject(): JSObject {
        val svc = SpotibaiPlaybackService.instance
        val p = svc?.player() ?: controller
        val stateName = when (p?.playbackState) {
            Player.STATE_IDLE -> "IDLE"
            Player.STATE_BUFFERING -> "BUFFERING"
            Player.STATE_READY -> "READY"
            Player.STATE_ENDED -> "ENDED"
            else -> "UNCONNECTED"
        }
        return JSObject().apply {
            put("isPlaying", p?.isPlaying ?: false)
            put("playbackState", stateName)
            put("positionMs", (p?.currentPosition ?: 0L).coerceAtLeast(0L))
            put("durationMs", (p?.duration ?: 0L).coerceAtLeast(0L))
            put("videoId", svc?.currentVideoId)
            put("title", p?.mediaMetadata?.title?.toString())
            put("error", svc?.lastError)
        }
    }

    @Command
    fun setEventChannel(invoke: Invoke) {
        val args = invoke.parseArgs(RegisterListenerArgs::class.java)
        SpotibaiPlaybackService.eventChannel = args.channel
        invoke.resolve(JSObject())
    }

    @Command
    fun loadAndPlay(invoke: Invoke) {
        val args = invoke.parseArgs(LoadAndPlayArgs::class.java)
        if (args.url.isBlank()) {
            invoke.reject("url is required")
            return
        }
        mainHandler.post {
            maybeRequestNotificationPermission()
            ensureController(
                onReady = {
                    val svc = SpotibaiPlaybackService.instance
                    if (svc == null) {
                        invoke.reject("PlaybackService connected but instance unavailable")
                        return@ensureController
                    }
                    svc.loadAndPlay(
                        url = args.url,
                        videoId = args.videoId,
                        title = args.title,
                        artist = args.artist,
                        album = args.album,
                        artworkUrl = args.artworkUrl,
                        startPositionMs = args.startPositionMs,
                        headers = args.headers,
                        hasNext = args.hasNext,
                        hasPrevious = args.hasPrevious,
                        evictCache = args.evictCache,
                        crossfadeMs = args.crossfadeMs,
                    )
                    invoke.resolve(statusObject())
                },
                onError = { err ->
                    invoke.reject("Failed to connect Media3 service: ${err.message}")
                },
            )
        }
    }

    @Command
    fun pause(invoke: Invoke) {
        mainHandler.post {
            SpotibaiPlaybackService.instance?.finishCrossfade()
            (SpotibaiPlaybackService.instance?.player() ?: controller)?.pause()
            invoke.resolve(statusObject())
        }
    }

    @Command
    fun resume(invoke: Invoke) {
        mainHandler.post {
            SpotibaiPlaybackService.instance?.finishCrossfade()
            (SpotibaiPlaybackService.instance?.player() ?: controller)?.play()
            invoke.resolve(statusObject())
        }
    }

    @Command
    fun seek(invoke: Invoke) {
        val args = invoke.parseArgs(SeekArgs::class.java)
        mainHandler.post {
            val svc = SpotibaiPlaybackService.instance
            if (svc != null) {
                svc.seekTo(args.positionMs)
            } else {
                controller?.seekTo(args.positionMs.coerceAtLeast(0L))
            }
            invoke.resolve(statusObject())
        }
    }

    @Command
    fun stop(invoke: Invoke) {
        mainHandler.post {
            SpotibaiPlaybackService.instance?.finishCrossfade()
            (SpotibaiPlaybackService.instance?.player() ?: controller)?.stop()
            invoke.resolve(statusObject())
        }
    }

    @Command
    fun status(invoke: Invoke) {
        mainHandler.post {
            invoke.resolve(statusObject())
        }
    }

    @Command
    fun setNavigation(invoke: Invoke) {
        val args = invoke.parseArgs(NavigationArgs::class.java)
        mainHandler.post {
            SpotibaiPlaybackService.instance?.setNavigation(args.hasNext, args.hasPrevious)
            invoke.resolve(JSObject())
        }
    }

    @Command
    fun takeLevels(invoke: Invoke) {
        val slices = AudioLevelsTap.takeSlices()
        val arr = JSONArray()
        for (s in slices) {
            val dbArr = JSONArray()
            for (v in s.db) {
                dbArr.put(if (v.isFinite()) v.toDouble() else -140.0)
            }
            arr.put(
                JSObject().apply {
                    put("startMs", s.startMs)
                    put("rate", s.rate)
                    put("rms", if (s.rms.isFinite()) s.rms.toDouble() else 0.0)
                    put("db", dbArr)
                }
            )
        }
        invoke.resolve(JSObject().apply { put("slices", arr) })
    }
}
