package com.spotibai.app

import android.graphics.Color
import android.os.Bundle
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  @Volatile private var safeTopDp = 0f
  @Volatile private var safeBottomDp = 0f

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge(
      statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
      navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
    )
    super.onCreate(savedInstanceState)
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webView.setBackgroundColor(Color.BLACK)
    webView.addJavascriptInterface(object {
      @JavascriptInterface fun top(): Float = safeTopDp
      @JavascriptInterface fun bottom(): Float = safeBottomDp
    }, "SpotibaiInsets")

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
