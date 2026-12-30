package com.spotibai.ytm

import android.Manifest
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Message
import android.view.View
import android.webkit.ConsoleMessage
import android.webkit.JavascriptInterface
import android.webkit.JsPromptResult
import android.webkit.JsResult
import android.webkit.PermissionRequest
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebView
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  @Volatile private var safeTopDp = 0f
  @Volatile private var safeBottomDp = 0f
  private var pendingMicRequest: PermissionRequest? = null

  private val requestAudioPermission =
    registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
      val req = pendingMicRequest
      pendingMicRequest = null
      if (req != null) {
        if (granted) req.grant(arrayOf(PermissionRequest.RESOURCE_AUDIO_CAPTURE))
        else req.deny()
      }
    }

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge(
      statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
      navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
    )
    super.onCreate(savedInstanceState)
  }

  override fun onDestroy() {
    pendingMicRequest?.deny()
    pendingMicRequest = null
    super.onDestroy()
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webView.setBackgroundColor(Color.BLACK)
    webView.addJavascriptInterface(object {
      @JavascriptInterface fun top(): Float = safeTopDp
      @JavascriptInterface fun bottom(): Float = safeBottomDp
    }, "SpotibaiInsets")

    // Preserve Tauri's existing WebChromeClient while granting WebView audio capture for /recognize.
    val previousClient = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) webView.webChromeClient else null
    webView.webChromeClient = object : WebChromeClient() {
      override fun onPermissionRequest(request: PermissionRequest) {
        val wantsAudio = request.resources.contains(PermissionRequest.RESOURCE_AUDIO_CAPTURE)
        if (!wantsAudio) {
          previousClient?.onPermissionRequest(request) ?: request.deny()
          return
        }
        val granted = ContextCompat.checkSelfPermission(
          this@MainActivity,
          Manifest.permission.RECORD_AUDIO
        ) == PackageManager.PERMISSION_GRANTED
        if (granted) {
          request.grant(arrayOf(PermissionRequest.RESOURCE_AUDIO_CAPTURE))
        } else {
          pendingMicRequest?.deny()
          pendingMicRequest = request
          requestAudioPermission.launch(Manifest.permission.RECORD_AUDIO)
        }
      }

      override fun onPermissionRequestCanceled(request: PermissionRequest) {
        if (pendingMicRequest == request) pendingMicRequest = null
        previousClient?.onPermissionRequestCanceled(request)
      }

      override fun onShowFileChooser(
        view: WebView?,
        filePathCallback: ValueCallback<Array<Uri>>?,
        fileChooserParams: FileChooserParams?
      ): Boolean = previousClient?.onShowFileChooser(view, filePathCallback, fileChooserParams) ?: false

      override fun onConsoleMessage(consoleMessage: ConsoleMessage?): Boolean =
        previousClient?.onConsoleMessage(consoleMessage) ?: super.onConsoleMessage(consoleMessage)

      override fun onProgressChanged(view: WebView?, newProgress: Int) {
        previousClient?.onProgressChanged(view, newProgress)
      }

      override fun onReceivedTitle(view: WebView?, title: String?) {
        previousClient?.onReceivedTitle(view, title)
      }

      override fun onJsAlert(view: WebView?, url: String?, message: String?, result: JsResult?): Boolean =
        previousClient?.onJsAlert(view, url, message, result) ?: super.onJsAlert(view, url, message, result)

      override fun onJsConfirm(view: WebView?, url: String?, message: String?, result: JsResult?): Boolean =
        previousClient?.onJsConfirm(view, url, message, result) ?: super.onJsConfirm(view, url, message, result)

      override fun onJsPrompt(
        view: WebView?,
        url: String?,
        message: String?,
        defaultValue: String?,
        result: JsPromptResult?
      ): Boolean = previousClient?.onJsPrompt(view, url, message, defaultValue, result)
        ?: super.onJsPrompt(view, url, message, defaultValue, result)

      override fun onShowCustomView(view: View?, callback: CustomViewCallback?) {
        previousClient?.onShowCustomView(view, callback)
      }

      override fun onHideCustomView() {
        previousClient?.onHideCustomView()
      }

      override fun onCreateWindow(view: WebView?, isDialog: Boolean, isUserGesture: Boolean, resultMsg: Message?): Boolean =
        previousClient?.onCreateWindow(view, isDialog, isUserGesture, resultMsg) ?: false

      override fun onCloseWindow(window: WebView?) {
        previousClient?.onCloseWindow(window)
      }
    }

    // Android WebView does not expose system navigation-bar height in env(safe-area-inset-bottom).
    ViewCompat.setOnApplyWindowInsetsListener(webView) { view, insets ->
      val bars = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
      )
      val d = view.resources.displayMetrics.density.coerceAtLeast(1f)
      safeTopDp = bars.top / d
      safeBottomDp = bars.bottom / d
      webView.evaluateJavascript(
        "document.documentElement.style.setProperty('--safe-top','${safeTopDp}px');" +
          "document.documentElement.style.setProperty('--safe-bottom','${safeBottomDp}px');",
        null
      )
      insets
    }
    ViewCompat.requestApplyInsets(webView)
  }
}
