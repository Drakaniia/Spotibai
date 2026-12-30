package com.spotibai.spotify

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.FileProvider
import java.io.File
import java.lang.ref.WeakReference

/** Hands downloaded update APKs to Android's package installer and opens release URLs. */
object InstallerBridge {
    const val NEEDS_PERMISSION = "needs_install_permission"
    private const val PREFS_NAME = "apk_installer"
    private const val PENDING_INSTALL_APK = "pending_install_apk"

    @Volatile
    private var activityRef: WeakReference<ComponentActivity>? = null
    @Volatile
    private var permissionLauncher: ActivityResultLauncher<Intent>? = null

    @JvmStatic
    external fun registerNative()

    fun attach(activity: ComponentActivity) {
        activityRef = WeakReference(activity)
        registerNative()
        permissionLauncher = activity.registerForActivityResult(
            ActivityResultContracts.StartActivityForResult(),
        ) {
            val prefs = activity.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            val pendingPath = prefs.getString(PENDING_INSTALL_APK, null)
            if (pendingPath.isNullOrBlank()) return@registerForActivityResult
            if (activity.packageManager.canRequestPackageInstalls()) {
                prefs.edit().remove(PENDING_INSTALL_APK).apply()
                launchInstallIntent(activity, pendingPath)
            }
        }
        resumePendingIfGranted(activity)
    }

    fun detach(activity: ComponentActivity) {
        if (activityRef?.get() === activity) {
            activityRef = null
            permissionLauncher = null
        }
    }

    private fun resumePendingIfGranted(activity: Activity) {
        val prefs = activity.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val pendingPath = prefs.getString(PENDING_INSTALL_APK, null)
        if (!pendingPath.isNullOrBlank() && activity.packageManager.canRequestPackageInstalls()) {
            prefs.edit().remove(PENDING_INSTALL_APK).apply()
            try {
                launchInstallIntent(activity, pendingPath)
            } catch (_: Exception) {
                // Ignore stale/unreadable pending APK on startup.
            }
        }
    }

    @JvmStatic
    fun installApk(path: String): String {
        val activity = activityRef?.get() ?: return "error:Activity is unavailable"
        val file = File(path)
        if (!file.isFile) return "error:Update file is missing"
        val prefs = activity.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        if (!activity.packageManager.canRequestPackageInstalls()) {
            prefs.edit().putString(PENDING_INSTALL_APK, path).apply()
            val settings = Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:${activity.packageName}"),
            )
            val launcher = permissionLauncher
            activity.runOnUiThread {
                if (launcher != null) {
                    launcher.launch(settings)
                } else {
                    activity.startActivity(settings.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                }
            }
            return NEEDS_PERMISSION
        }
        prefs.edit().remove(PENDING_INSTALL_APK).apply()
        return try {
            launchInstallIntent(activity, path)
            "started"
        } catch (e: Exception) {
            "error:${e.message ?: "Install failed"}"
        }
    }

    @JvmStatic
    fun openUrl(url: String): String {
        val activity = activityRef?.get() ?: return "error:Activity is unavailable"
        val parsed = Uri.parse(url)
        if (parsed.scheme != "https" || parsed.host != "github.com") {
            return "error:Refusing to open non-GitHub URL"
        }
        return try {
            val intent = Intent(Intent.ACTION_VIEW, parsed).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            activity.runOnUiThread { activity.startActivity(intent) }
            "ok"
        } catch (e: Exception) {
            "error:${e.message ?: "Could not open URL"}"
        }
    }

    private fun launchInstallIntent(activity: Activity, path: String) {
        val file = File(path)
        if (!file.isFile) return
        val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.fileprovider", file)
        val intent = Intent(Intent.ACTION_VIEW)
            .setDataAndType(uri, "application/vnd.android.package-archive")
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        activity.runOnUiThread { activity.startActivity(intent) }
    }
}
