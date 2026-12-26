package com.spotibai.app

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import android.webkit.WebView
import androidx.activity.result.ActivityResult
import androidx.core.content.FileProvider
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File

@InvokeArg
class InstallArgs {
    var path: String = ""
}

/** Hands a downloaded update APK to the system package installer. */
@TauriPlugin
class InstallerPlugin(private val activity: Activity) : Plugin(activity) {
    private val prefs = activity.getSharedPreferences("apk_installer", Context.MODE_PRIVATE)

    override fun load(webView: WebView) {
        super.load(webView)
        // Resume a pending APK install if Android recreated the app after granting the permission.
        val pendingPath = prefs.getString(PENDING_INSTALL_APK, null)
        if (!pendingPath.isNullOrBlank() && activity.packageManager.canRequestPackageInstalls()) {
            prefs.edit().remove(PENDING_INSTALL_APK).apply()
            try {
                val intent = buildInstallIntent(pendingPath) ?: return
                activity.runOnUiThread { activity.startActivity(intent) }
            } catch (_: Exception) {
                // Ignore stale/unreadable pending APK on startup.
            }
        }
    }

    @Command
    fun install(invoke: Invoke) {
        val args = invoke.parseArgs(InstallArgs::class.java)
        val file = File(args.path)
        if (!file.isFile) {
            invoke.reject("update file is missing")
            return
        }
        if (!activity.packageManager.canRequestPackageInstalls()) {
            prefs.edit().putString(PENDING_INSTALL_APK, args.path).apply()
            // Omit FLAG_ACTIVITY_NEW_TASK so startActivityForResult waits until the user returns.
            val settings = Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:${activity.packageName}"),
            )
            activity.runOnUiThread {
                startActivityForResult(invoke, settings, "onInstallPermissionResult")
            }
            return
        }
        prefs.edit().remove(PENDING_INSTALL_APK).apply()
        val intent = buildInstallIntent(args.path)
        if (intent == null) {
            invoke.reject("update file is missing")
            return
        }
        activity.runOnUiThread {
            activity.startActivity(intent)
            invoke.resolve(JSObject())
        }
    }

    @ActivityCallback
    fun onInstallPermissionResult(invoke: Invoke, @Suppress("UNUSED_PARAMETER") result: ActivityResult) {
        val pendingPath = prefs.getString(PENDING_INSTALL_APK, null)
        if (!activity.packageManager.canRequestPackageInstalls()) {
            invoke.reject(NEEDS_PERMISSION)
            return
        }
        prefs.edit().remove(PENDING_INSTALL_APK).apply()
        if (pendingPath.isNullOrBlank()) {
            invoke.reject("update file is missing")
            return
        }
        try {
            val intent = buildInstallIntent(pendingPath)
            if (intent == null) {
                invoke.reject("update file is missing")
                return
            }
            activity.runOnUiThread {
                activity.startActivity(intent)
                invoke.resolve(JSObject())
            }
        } catch (e: Exception) {
            invoke.reject(e.message ?: "install failed")
        }
    }

    private fun buildInstallIntent(path: String): Intent? {
        val file = File(path)
        if (!file.isFile) return null
        val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.fileprovider", file)
        return Intent(Intent.ACTION_VIEW)
            .setDataAndType(uri, "application/vnd.android.package-archive")
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
    }

    companion object {
        // The frontend matches this string to explain the permission screen.
        const val NEEDS_PERMISSION = "needs_install_permission"
        private const val PENDING_INSTALL_APK = "pending_install_apk"
    }
}
