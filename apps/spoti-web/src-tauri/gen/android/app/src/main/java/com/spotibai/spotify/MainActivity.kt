package com.spotibai.spotify

import android.annotation.SuppressLint
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.net.http.SslError
import android.os.Build
import android.os.Bundle
import android.os.Message
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.Toast
import androidx.appcompat.app.AlertDialog
import android.webkit.ConsoleMessage
import android.webkit.CookieManager
import android.webkit.GeolocationPermissions
import android.webkit.JavascriptInterface
import android.webkit.JsPromptResult
import android.webkit.JsResult
import android.webkit.PermissionRequest
import android.webkit.RenderProcessGoneDetail
import android.webkit.SslErrorHandler
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.webkit.ServiceWorkerClientCompat
import androidx.webkit.ServiceWorkerControllerCompat
import androidx.webkit.UserAgentMetadata
import androidx.webkit.WebSettingsCompat
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.io.ByteArrayInputStream
import java.io.File
import java.io.FileInputStream
import java.io.InputStream

private const val SPOTIFY_HOME_URL = "https://open.spotify.com/"
private const val LOCAL_AUDIO_PREFIX = "https://open.spotify.com/__spotibai_audio/"

class MainActivity : TauriActivity() {
  @Volatile
  private var currentPageUrl: String = SPOTIFY_HOME_URL
  @Volatile
  private var authOverlayOpen: Boolean = false
  private var appWebView: RustWebView? = null
  private var authWebView: WebView? = null
  private var authPageUrl: String = ""
  private var authDefaultUserAgentMetadata: UserAgentMetadata? = null
  private var authUsingMobileChromeIdentity: Boolean = false
  private var popupWebView: WebView? = null
  private var sessionImportButton: Button? = null
  private var serviceWorkerInstalled = false
  private val noopMp4: ByteArray by lazy { AdblockBridge.getNoopMedia(AdblockBridge.ACTION_REDIRECT_MP4) }
  private val noopMp3: ByteArray by lazy { AdblockBridge.getNoopMedia(AdblockBridge.ACTION_REDIRECT_MP3) }

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    InstallerBridge.attach(this)

    window.decorView.setBackgroundColor(Color.BLACK)
    WindowCompat.getInsetsController(window, window.decorView).apply {
      isAppearanceLightStatusBars = false
      isAppearanceLightNavigationBars = false
    }

    // Handle hardware/gesture Back by closing OAuth popups or auth overlays first, then navigating WebView history.
    onBackPressedDispatcher.addCallback(
      this,
      object : OnBackPressedCallback(true) {
        override fun handleOnBackPressed() {
          val popup = popupWebView
          if (popup != null) {
            if (popup.canGoBack()) {
              popup.goBack()
            } else {
              closeAuthPopup()
            }
            return
          }
          val auth = authWebView
          if (auth != null) {
            if (auth.canGoBack()) {
              auth.goBack()
            } else {
              closeAuthWebView()
            }
            return
          }
          val webView = appWebView ?: return
          webView.evaluateJavascript(
            "(function(){try{return Boolean(window.__spotibaiHandleBack && window.__spotibaiHandleBack());}catch(_){return false;}})()",
          ) { result ->
            if (result != "true" && webView.canGoBack()) {
              webView.goBack()
            }
          }
        }
      },
    )
  }

  override fun onPause() {
    authWebView?.onPause()
    popupWebView?.onPause()
    CookieManager.getInstance().flush()
    super.onPause()
  }

  override fun onResume() {
    super.onResume()
    authWebView?.onResume()
    popupWebView?.onResume()
  }

  override fun onDestroy() {
    closeAuthWebView()
    InstallerBridge.detach(this)
    super.onDestroy()
  }

  @SuppressLint("SetJavaScriptEnabled")
  override fun setContentView(view: View?) {
    if (view is RustWebView) {
      configureWebView(view)
    }
    super.setContentView(view)
    if (view is RustWebView) {
      installSessionImportButton()
    }
  }

  private fun applySystemInsets(view: View) {
    ViewCompat.setOnApplyWindowInsetsListener(view) { v, insets ->
      val bars = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout(),
      )
      val lp = v.layoutParams
      if (lp is ViewGroup.MarginLayoutParams) {
        lp.setMargins(bars.left, bars.top, bars.right, bars.bottom)
        v.layoutParams = lp
        v.setPadding(0, 0, 0, 0)
      } else {
        v.setPadding(bars.left, bars.top, bars.right, bars.bottom)
      }
      WindowInsetsCompat.CONSUMED
    }
    ViewCompat.requestApplyInsets(view)
  }

  private fun resolveChromeVersion(): Pair<String, String> {
    val defaultUa = runCatching { WebSettings.getDefaultUserAgent(this) }.getOrNull().orEmpty()
    val match = Regex("""Chrome/(\d+)\.(\d+\.\d+\.\d+)""").find(defaultUa)
    return if (match != null) {
      val major = match.groupValues[1]
      Pair(major, "$major.${match.groupValues[2]}")
    } else {
      Pair("136", "136.0.0.0")
    }
  }

  private fun resolveLinuxArch(): Triple<String, String, Int> {
    val primaryAbi = Build.SUPPORTED_ABIS.firstOrNull().orEmpty().lowercase()
    return when {
      primaryAbi.contains("arm64") -> Triple("aarch64", "arm", 64)
      primaryAbi.contains("arm") -> Triple("armv7l", "arm", 32)
      primaryAbi.contains("x86_64") -> Triple("x86_64", "x86", 64)
      primaryAbi.contains("x86") -> Triple("i686", "x86", 32)
      else -> Triple("aarch64", "arm", 64)
    }
  }

  // Keep UA, Client Hints (Sec-CH-UA*), and X-Requested-With aligned for the desktop player
  // on open.spotify.com. Auth pages never use this desktop identity; they run in authWebView.
  private fun applyDesktopBrowserIdentity(settings: WebSettings) {
    val (chromeMajor, chromeFull) = resolveChromeVersion()
    val (uaArch, chArch, bitness) = resolveLinuxArch()
    settings.userAgentString =
      "Mozilla/5.0 (X11; Linux $uaArch) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/$chromeFull Safari/537.36"

    if (WebViewFeature.isFeatureSupported(WebViewFeature.REQUESTED_WITH_HEADER_ALLOW_LIST)) {
      runCatching {
        WebSettingsCompat.setRequestedWithHeaderOriginAllowList(settings, emptySet())
      }
    }

    if (WebViewFeature.isFeatureSupported(WebViewFeature.USER_AGENT_METADATA)) {
      runCatching {
        val metadata = UserAgentMetadata.Builder()
          .setBrandVersionList(
            listOf(
              UserAgentMetadata.BrandVersion.Builder()
                .setBrand("Chromium")
                .setMajorVersion(chromeMajor)
                .setFullVersion(chromeFull)
                .build(),
              UserAgentMetadata.BrandVersion.Builder()
                .setBrand("Google Chrome")
                .setMajorVersion(chromeMajor)
                .setFullVersion(chromeFull)
                .build(),
              UserAgentMetadata.BrandVersion.Builder()
                .setBrand("Not)A;Brand")
                .setMajorVersion("99")
                .setFullVersion("99.0.0.0")
                .build(),
            ),
          )
          .setFullVersion(chromeFull)
          .setPlatform("Linux")
          .setPlatformVersion("6.6.0")
          .setArchitecture(chArch)
          .setBitness(bitness)
          .setModel("")
          .setMobile(false)
          .setWow64(false)
          .build()
        WebSettingsCompat.setUserAgentMetadata(settings, metadata)
      }
    }
  }

  // Restore the genuine unmodified Android WebView identity after leaving Google OAuth.
  private fun restoreDefaultAndroidWebViewIdentity(settings: WebSettings) {
    settings.userAgentString = null
    if (WebViewFeature.isFeatureSupported(WebViewFeature.REQUESTED_WITH_HEADER_ALLOW_LIST)) {
      runCatching {
        WebSettingsCompat.setRequestedWithHeaderOriginAllowList(settings, emptySet())
      }
    }
    if (WebViewFeature.isFeatureSupported(WebViewFeature.USER_AGENT_METADATA)) {
      authDefaultUserAgentMetadata?.let { defaultMeta ->
        runCatching {
          WebSettingsCompat.setUserAgentMetadata(settings, defaultMeta)
        }
      }
    }
  }

  // Google OAuth rejects `; wv` / `Version/4.0` with 403 disallowed_useragent; strip only those
  // WebView markers while keeping an authentic Android mobile UA and Client Hints.
  private fun applyAndroidMobileChromeIdentity(settings: WebSettings) {
    val defaultUa = runCatching { WebSettings.getDefaultUserAgent(this) }.getOrNull().orEmpty()
    val (chromeMajor, chromeFull) = resolveChromeVersion()
    val mobileUa = if (defaultUa.isNotEmpty()) {
      defaultUa
        .replace(Regex(""";\s*wv\b"""), "")
        .replace(Regex("""Version/\d+(?:\.\d+)*\s+"""), "")
    } else {
      "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/$chromeFull Mobile Safari/537.36"
    }
    settings.userAgentString = mobileUa

    if (WebViewFeature.isFeatureSupported(WebViewFeature.REQUESTED_WITH_HEADER_ALLOW_LIST)) {
      runCatching {
        WebSettingsCompat.setRequestedWithHeaderOriginAllowList(settings, emptySet())
      }
    }

    if (WebViewFeature.isFeatureSupported(WebViewFeature.USER_AGENT_METADATA)) {
      runCatching {
        val metadata = UserAgentMetadata.Builder()
          .setBrandVersionList(
            listOf(
              UserAgentMetadata.BrandVersion.Builder()
                .setBrand("Chromium")
                .setMajorVersion(chromeMajor)
                .setFullVersion(chromeFull)
                .build(),
              UserAgentMetadata.BrandVersion.Builder()
                .setBrand("Google Chrome")
                .setMajorVersion(chromeMajor)
                .setFullVersion(chromeFull)
                .build(),
              UserAgentMetadata.BrandVersion.Builder()
                .setBrand("Not)A;Brand")
                .setMajorVersion("99")
                .setFullVersion("99.0.0.0")
                .build(),
            ),
          )
          .setFullVersion(chromeFull)
          .setPlatform("Android")
          .setPlatformVersion(Build.VERSION.RELEASE.takeIf { !it.isNullOrBlank() } ?: "13")
          .setArchitecture("")
          .setBitness(UserAgentMetadata.BITNESS_DEFAULT)
          .setModel(Build.MODEL.orEmpty())
          .setMobile(true)
          .setWow64(false)
          .build()
        WebSettingsCompat.setUserAgentMetadata(settings, metadata)
      }
    }
  }

  private fun isSpotifyHomeUrl(url: String): Boolean {
    val uri = runCatching { Uri.parse(url) }.getOrNull() ?: return false
    return uri.scheme.equals("https", ignoreCase = true) &&
      uri.host.equals("open.spotify.com", ignoreCase = true)
  }

  private fun isGoogleOAuthUrl(url: String): Boolean {
    val host = runCatching { Uri.parse(url).host?.lowercase() }.getOrNull() ?: return false
    return host == "accounts.google.com" ||
      host == "accounts.youtube.com" ||
      host == "gds.google.com" ||
      host == "consent.google.com" ||
      host == "myaccount.google.com"
  }

  private fun configureWebView(webView: RustWebView) {
    appWebView = webView
    webView.setBackgroundColor(Color.BLACK)
    applySystemInsets(webView)

    // Enable DevTools only on debug builds so failed login requests can be inspected.
    WebView.setWebContentsDebuggingEnabled(BuildConfig.DEBUG)

    // Disable long-press browser context menu.
    webView.isLongClickable = false
    webView.setOnLongClickListener { true }

    webView.settings.apply {
      useWideViewPort = true
      loadWithOverviewMode = true
      setSupportZoom(false)
      builtInZoomControls = false
      displayZoomControls = false
      setSupportMultipleWindows(true)
      javaScriptCanOpenWindowsAutomatically = true
      mediaPlaybackRequiresUserGesture = false
      domStorageEnabled = true
      databaseEnabled = true
      mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
    }
    // Use authentic Android mobile Chrome identity (stripped of WebView `; wv` markers) so
    // Spotify's connect-state/track-playback backend delivers playback commands on Android WebView.
    applyAndroidMobileChromeIdentity(webView.settings)

    // Third-party cookies are disabled by default on Android WebView; Spotify login,
    // reCAPTCHA, and OAuth providers require them.
    CookieManager.getInstance().apply {
      setAcceptCookie(true)
      setAcceptThirdPartyCookies(webView, true)
    }

    // Tauri calls setContentView immediately after setWebViewClient(RustWebViewClient)
    // and before the posted loadUrl runs, so wrapping here intercepts every request from t=0.
    val delegate: WebViewClient = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      webView.webViewClient
    } else {
      RustWebViewClient(webView, this)
    }
    webView.webViewClient = AdblockWebViewClient(delegate)

    val chromeDelegate: WebChromeClient? = when {
      WebViewFeature.isFeatureSupported(WebViewFeature.GET_WEB_CHROME_CLIENT) ->
        WebViewCompat.getWebChromeClient(webView)
      Build.VERSION.SDK_INT >= Build.VERSION_CODES.O ->
        webView.webChromeClient
      else -> null
    }
    webView.webChromeClient = AuthWebChromeClient(chromeDelegate)

    if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) {
      WebViewCompat.addWebMessageListener(
        webView,
        "SpotibaiDownloadsBridge",
        setOf("https://open.spotify.com"),
      ) { _, message, _, isMainFrame, _ ->
        if (!isMainFrame) return@addWebMessageListener
        val raw = try {
          message.data
        } catch (_: IllegalStateException) {
          null
        } ?: return@addWebMessageListener
        DownloadBridge.sendCommand(raw)
      }
    } else {
      webView.addJavascriptInterface(
        object {
          @JavascriptInterface
          fun postMessage(raw: String) {
            val pageUrl = currentPageUrl
            if (pageUrl.startsWith("https://open.spotify.com/")) {
              DownloadBridge.sendCommand(raw)
            }
          }
        },
        "SpotibaiDownloadsBridge",
      )
    }

    installServiceWorkerBlocker()
  }

  private fun installServiceWorkerBlocker() {
    if (serviceWorkerInstalled) return
    if (
      !WebViewFeature.isFeatureSupported(WebViewFeature.SERVICE_WORKER_BASIC_USAGE) ||
      !WebViewFeature.isFeatureSupported(WebViewFeature.SERVICE_WORKER_SHOULD_INTERCEPT_REQUEST)
    ) {
      return
    }
    serviceWorkerInstalled = true
    ServiceWorkerControllerCompat.getInstance().setServiceWorkerClient(
      object : ServiceWorkerClientCompat() {
        override fun shouldInterceptRequest(request: WebResourceRequest): WebResourceResponse? {
          return interceptIfBlocked(request)
        }
      },
    )
  }

  private fun interceptIfBlocked(request: WebResourceRequest): WebResourceResponse? {
    val url = request.url.toString()
    val headers = request.requestHeaders

    if (url.startsWith(LOCAL_AUDIO_PREFIX)) {
      return serveLocalAudio(url, headers)
    }

    // Never run adblock (including process-wide ServiceWorker interception) during auth flows.
    if (authOverlayOpen || AdblockBridge.isAuthUrl(currentPageUrl)) {
      return null
    }

    val sourceUrl = findHeader(headers, "Referer")
      ?: findHeader(headers, "Origin")
      ?: currentPageUrl
    val resourceType = inferResourceType(request, headers)
    val method = request.method ?: "GET"

    return when (AdblockBridge.checkUrl(url, sourceUrl, resourceType, method)) {
      AdblockBridge.ACTION_BLOCK -> WebResourceResponse(
        "text/plain",
        "UTF-8",
        403,
        "Blocked",
        mapOf("Cache-Control" to "no-store"),
        ByteArrayInputStream(ByteArray(0)),
      )
      AdblockBridge.ACTION_REDIRECT_MP4 -> buildMediaRedirectResponse("video/mp4", noopMp4, headers)
      AdblockBridge.ACTION_REDIRECT_MP3 -> buildMediaRedirectResponse("audio/mpeg", noopMp3, headers)
      else -> null
    }
  }

  private fun buildMediaRedirectResponse(
    mime: String,
    body: ByteArray,
    reqHeaders: Map<String, String>?,
  ): WebResourceResponse {
    val range = findHeader(reqHeaders, "Range")?.let { parseByteRange(it, body.size) }
    val slice = if (range != null) body.copyOfRange(range.first, range.second + 1) else body
    val status = if (range != null) 206 else 200
    val reason = if (range != null) "Partial Content" else "OK"
    val respHeaders = mutableMapOf(
      "Content-Length" to slice.size.toString(),
      "Accept-Ranges" to "bytes",
      "Cache-Control" to "no-store",
    )
    if (range != null) {
      respHeaders["Content-Range"] = "bytes ${range.first}-${range.second}/${body.size}"
    }
    val origin = findHeader(reqHeaders, "Origin")
    if (!origin.isNullOrEmpty()) {
      respHeaders["Access-Control-Allow-Origin"] = origin
      respHeaders["Access-Control-Allow-Credentials"] = "true"
      respHeaders["Vary"] = "Origin"
    } else {
      respHeaders["Access-Control-Allow-Origin"] = "*"
    }
    return WebResourceResponse(mime, null, status, reason, respHeaders, ByteArrayInputStream(slice))
  }

  private fun serveLocalAudio(
    url: String,
    reqHeaders: Map<String, String>?,
  ): WebResourceResponse {
    val videoId = url.removePrefix(LOCAL_AUDIO_PREFIX).substringBefore('?').substringBefore('#').substringBefore('/').trim()
    val resolved = if (videoId.isNotEmpty()) DownloadBridge.resolveAudioPath(videoId) else ""
    if (resolved.isEmpty()) {
      return WebResourceResponse(
        "text/plain",
        "UTF-8",
        404,
        "Not Found",
        mapOf("Cache-Control" to "no-store"),
        ByteArrayInputStream(ByteArray(0)),
      )
    }
    val sep = resolved.indexOf('\n')
    val path = if (sep >= 0) resolved.substring(0, sep) else resolved
    val mime = if (sep >= 0) resolved.substring(sep + 1) else "audio/mp4"
    val file = File(path)
    if (!file.isFile) {
      return WebResourceResponse(
        "text/plain",
        "UTF-8",
        404,
        "Not Found",
        mapOf("Cache-Control" to "no-store"),
        ByteArrayInputStream(ByteArray(0)),
      )
    }
    val total = file.length()
    val range = findHeader(reqHeaders, "Range")?.let { parseLongByteRange(it, total) }
    val start = range?.first ?: 0L
    val end = range?.second ?: (total - 1L).coerceAtLeast(0L)
    val len = if (total == 0L) 0L else (end - start + 1L)
    val fis = FileInputStream(file)
    if (start > 0L) {
      var remaining = start
      while (remaining > 0L) {
        val skipped = fis.skip(remaining)
        if (skipped <= 0L) break
        remaining -= skipped
      }
    }
    val limited: InputStream = object : InputStream() {
      private var left = len
      override fun read(): Int {
        if (left <= 0L) return -1
        val b = fis.read()
        if (b >= 0) left--
        return b
      }
      override fun read(b: ByteArray, off: Int, count: Int): Int {
        if (left <= 0L) return -1
        val toRead = minOf(count.toLong(), left).toInt()
        val n = fis.read(b, off, toRead)
        if (n > 0) left -= n.toLong()
        return n
      }
      override fun close() {
        fis.close()
      }
    }
    val respHeaders = mutableMapOf(
      "Content-Length" to len.toString(),
      "Accept-Ranges" to "bytes",
      "Cache-Control" to "no-store",
    )
    if (range != null) {
      respHeaders["Content-Range"] = "bytes $start-$end/$total"
    }
    val status = if (range != null) 206 else 200
    val reason = if (range != null) "Partial Content" else "OK"
    return WebResourceResponse(mime, null, status, reason, respHeaders, limited)
  }

  // Run login & OAuth inside a clean stock WebView (no Tauri initScripts, window.ipc, adblock,
  // or desktop Linux UA spoofing) sharing the process CookieManager with appWebView.
  @SuppressLint("SetJavaScriptEnabled")
  private fun openAuthWebView(initialUrl: String) {
    runOnUiThread {
      val existing = authWebView
      if (existing != null) {
        val wantsGoogle = isGoogleOAuthUrl(initialUrl)
        if (wantsGoogle && !authUsingMobileChromeIdentity) {
          applyAndroidMobileChromeIdentity(existing.settings)
          authUsingMobileChromeIdentity = true
        } else if (!wantsGoogle && authUsingMobileChromeIdentity) {
          restoreDefaultAndroidWebViewIdentity(existing.settings)
          authUsingMobileChromeIdentity = false
        }
        authPageUrl = initialUrl
        updateSessionImportButton(initialUrl)
        existing.loadUrl(initialUrl)
        return@runOnUiThread
      }

      val root = findViewById<ViewGroup>(android.R.id.content) ?: return@runOnUiThread
      val authView = WebView(this).apply {
        setBackgroundColor(Color.BLACK)
        settings.apply {
          javaScriptEnabled = true
          domStorageEnabled = true
          databaseEnabled = true
          useWideViewPort = true
          loadWithOverviewMode = true
          setSupportZoom(false)
          builtInZoomControls = false
          displayZoomControls = false
          setSupportMultipleWindows(true)
          javaScriptCanOpenWindowsAutomatically = true
          mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
        }
        if (WebViewFeature.isFeatureSupported(WebViewFeature.REQUESTED_WITH_HEADER_ALLOW_LIST)) {
          runCatching {
            WebSettingsCompat.setRequestedWithHeaderOriginAllowList(settings, emptySet())
          }
        }
        if (WebViewFeature.isFeatureSupported(WebViewFeature.USER_AGENT_METADATA)) {
          authDefaultUserAgentMetadata = runCatching {
            WebSettingsCompat.getUserAgentMetadata(settings)
          }.getOrNull()
        }
        if (isGoogleOAuthUrl(initialUrl)) {
          applyAndroidMobileChromeIdentity(settings)
          authUsingMobileChromeIdentity = true
        } else {
          // Leave userAgentString and UserAgentMetadata completely untouched on Spotify auth pages.
          authUsingMobileChromeIdentity = false
        }

        val currentAuthView = this
        CookieManager.getInstance().apply {
          setAcceptCookie(true)
          setAcceptThirdPartyCookies(currentAuthView, true)
        }

        webViewClient = object : WebViewClient() {
          override fun shouldOverrideUrlLoading(
            view: WebView,
            request: WebResourceRequest,
          ): Boolean {
            if (!request.isForMainFrame) {
              val scheme = request.url.scheme?.lowercase()
              return scheme != "https" && scheme != "http" && scheme != "about"
            }
            val target = request.url.toString()
            if (isSpotifyHomeUrl(target)) {
              completeAuthSignIn(target)
              return true
            }
            if (!AdblockBridge.isAllowedTopLevel(target)) {
              return true
            }
            if (isGoogleOAuthUrl(target) && !authUsingMobileChromeIdentity) {
              applyAndroidMobileChromeIdentity(view.settings)
              authUsingMobileChromeIdentity = true
              view.loadUrl(target)
              return true
            }
            if (
              !isGoogleOAuthUrl(target) &&
              authUsingMobileChromeIdentity &&
              target.startsWith("https://accounts.spotify.com/") &&
              !target.contains("/callback")
            ) {
              restoreDefaultAndroidWebViewIdentity(view.settings)
              authUsingMobileChromeIdentity = false
              view.loadUrl(target)
              return true
            }
            return false
          }

          override fun onPageStarted(view: WebView, url: String, favicon: Bitmap?) {
            if (isSpotifyHomeUrl(url)) {
              view.stopLoading()
              completeAuthSignIn(url)
              return
            }
            authPageUrl = url
            updateSessionImportButton(url)
          }

          override fun onPageFinished(view: WebView, url: String) {
            authPageUrl = url
            CookieManager.getInstance().flush()
            updateSessionImportButton(url)
          }
        }

        webChromeClient = object : WebChromeClient() {
          override fun onCreateWindow(
            view: WebView,
            isDialog: Boolean,
            isUserGesture: Boolean,
            resultMsg: Message?,
          ): Boolean {
            val transport = resultMsg?.obj as? WebView.WebViewTransport ?: return false
            return openAuthPopup(transport, resultMsg)
          }

          override fun onCloseWindow(window: WebView) {
            if (window == popupWebView) {
              closeAuthPopup()
            } else if (window == authWebView) {
              closeAuthWebView()
            }
          }
        }
      }

      authWebView = authView
      authOverlayOpen = true
      authPageUrl = initialUrl
      root.addView(
        authView,
        FrameLayout.LayoutParams(
          ViewGroup.LayoutParams.MATCH_PARENT,
          ViewGroup.LayoutParams.MATCH_PARENT,
        ),
      )
      applySystemInsets(authView)
      sessionImportButton?.bringToFront()
      updateSessionImportButton(initialUrl)
      authView.loadUrl(initialUrl)
    }
  }

  private fun closeAuthWebView() {
    closeAuthPopup()
    val view = authWebView ?: return
    authWebView = null
    authPageUrl = ""
    authUsingMobileChromeIdentity = false
    authDefaultUserAgentMetadata = null
    authOverlayOpen = popupWebView != null
    (view.parent as? ViewGroup)?.removeView(view)
    view.stopLoading()
    view.destroy()
    CookieManager.getInstance().flush()
    updateSessionImportButton(currentPageUrl)
  }

  private fun completeAuthSignIn(targetUrl: String) {
    CookieManager.getInstance().flush()
    closeAuthWebView()
    appWebView?.loadUrl(targetUrl)
  }

  @SuppressLint("SetJavaScriptEnabled")
  private fun openAuthPopup(transport: WebView.WebViewTransport, resultMsg: Message): Boolean {
    val root = findViewById<ViewGroup>(android.R.id.content) ?: return false
    closeAuthPopup()

    val child = WebView(this).apply {
      setBackgroundColor(Color.BLACK)
      settings.apply {
        javaScriptEnabled = true
        domStorageEnabled = true
        databaseEnabled = true
        useWideViewPort = true
        loadWithOverviewMode = true
        setSupportZoom(false)
        builtInZoomControls = false
        displayZoomControls = false
        setSupportMultipleWindows(false)
        javaScriptCanOpenWindowsAutomatically = false
        mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
      }
      applyAndroidMobileChromeIdentity(settings)
      val popupView = this
      CookieManager.getInstance().apply {
        setAcceptCookie(true)
        setAcceptThirdPartyCookies(popupView, true)
      }
      webViewClient = object : WebViewClient() {
        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
          if (!request.isForMainFrame) {
            val scheme = request.url.scheme?.lowercase()
            return scheme != "https" && scheme != "http" && scheme != "about"
          }
          val target = request.url.toString()
          if (isSpotifyHomeUrl(target)) {
            completeAuthSignIn(target)
            return true
          }
          return !AdblockBridge.isAllowedTopLevel(target)
        }

        override fun onPageFinished(view: WebView, url: String) {
          CookieManager.getInstance().flush()
        }
      }
      webChromeClient = object : WebChromeClient() {
        override fun onCloseWindow(window: WebView) {
          closeAuthPopup()
        }
      }
    }

    popupWebView = child
    authOverlayOpen = true
    updateSessionImportButton(if (authWebView != null) authPageUrl else currentPageUrl)
    root.addView(
      child,
      FrameLayout.LayoutParams(
        ViewGroup.LayoutParams.MATCH_PARENT,
        ViewGroup.LayoutParams.MATCH_PARENT,
      ),
    )
    applySystemInsets(child)
    transport.webView = child
    resultMsg.sendToTarget()
    return true
  }

  private fun closeAuthPopup() {
    val child = popupWebView ?: return
    popupWebView = null
    authOverlayOpen = authWebView != null
    (child.parent as? ViewGroup)?.removeView(child)
    child.stopLoading()
    child.destroy()
    CookieManager.getInstance().flush()
    updateSessionImportButton(if (authWebView != null) authPageUrl else currentPageUrl)
  }

  private fun dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()

  private fun installSessionImportButton() {
    if (sessionImportButton != null) return
    val root = findViewById<ViewGroup>(android.R.id.content) ?: return
    val btn = Button(this).apply {
      text = "Sign in with desktop session"
      isAllCaps = false
      setTextColor(Color.WHITE)
      textSize = 13f
      setPadding(dp(18), dp(10), dp(18), dp(10))
      minHeight = dp(40)
      background = GradientDrawable().apply {
        shape = GradientDrawable.RECTANGLE
        cornerRadius = dp(999).toFloat()
        setColor(Color.parseColor("#181818"))
        setStroke(dp(1), Color.parseColor("#1ED760"))
      }
      visibility = View.GONE
      setOnClickListener { showSessionImportDialog() }
    }
    val params = FrameLayout.LayoutParams(
      ViewGroup.LayoutParams.WRAP_CONTENT,
      ViewGroup.LayoutParams.WRAP_CONTENT,
      Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL,
    ).apply {
      bottomMargin = dp(20)
    }
    root.addView(btn, params)
    ViewCompat.setOnApplyWindowInsetsListener(btn) { v, insets ->
      val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars())
      val lp = v.layoutParams as? ViewGroup.MarginLayoutParams
      if (lp != null) {
        lp.bottomMargin = bars.bottom + dp(20)
        v.layoutParams = lp
      }
      insets
    }
    sessionImportButton = btn
    updateSessionImportButton(currentPageUrl)
  }

  private fun updateSessionImportButton(url: String) {
    runOnUiThread {
      val show = popupWebView == null && url.startsWith("https://accounts.spotify.com/")
      sessionImportButton?.visibility = if (show) View.VISIBLE else View.GONE
    }
  }

  private fun showSessionImportDialog() {
    val container = LinearLayout(this).apply {
      orientation = LinearLayout.VERTICAL
      setPadding(dp(20), dp(12), dp(20), dp(4))
    }
    val input = EditText(this).apply {
      hint = "sp_dc=..."
      isSingleLine = true
      inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
    }
    container.addView(input)

    val dialog = AlertDialog.Builder(this)
      .setTitle("Sign in with desktop session")
      .setMessage("In Spotibai desktop, open your profile menu → Copy mobile login, then paste it here.")
      .setView(container)
      .setPositiveButton("Sign in", null)
      .setNeutralButton("Paste", null)
      .setNegativeButton("Cancel", null)
      .create()

    dialog.setOnShowListener {
      dialog.getButton(AlertDialog.BUTTON_NEUTRAL).setOnClickListener {
        val clip = getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
        val text = clip?.primaryClip?.getItemAt(0)?.coerceToText(this)?.toString()?.trim().orEmpty()
        if (text.isNotEmpty()) {
          input.setText(text)
          input.setSelection(text.length)
        } else {
          Toast.makeText(this, "Clipboard is empty", Toast.LENGTH_SHORT).show()
        }
      }
      dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
        val cookies = parseSpotifySessionCookies(input.text?.toString().orEmpty())
        if (cookies == null) {
          input.error = "Paste a valid sp_dc session token"
          return@setOnClickListener
        }
        applySpotifySessionCookies(cookies)
        dialog.dismiss()
      }
    }
    dialog.show()
  }

  private fun applySpotifySessionCookies(cookies: List<Pair<String, String>>) {
    val cm = CookieManager.getInstance()
    cm.setAcceptCookie(true)
    for ((name, value) in cookies) {
      cm.setCookie(SPOTIFY_HOME_URL, "$name=$value; Domain=.spotify.com; Path=/; Secure; HttpOnly")
    }
    cm.flush()
    closeAuthWebView()
    updateSessionImportButton(SPOTIFY_HOME_URL)
    Toast.makeText(this, "Session imported — opening Spotify", Toast.LENGTH_SHORT).show()
    appWebView?.loadUrl(SPOTIFY_HOME_URL)
  }

  private inner class AuthWebChromeClient(
    private val delegate: WebChromeClient?,
  ) : WebChromeClient() {
    override fun onCreateWindow(
      view: WebView,
      isDialog: Boolean,
      isUserGesture: Boolean,
      resultMsg: Message?,
    ): Boolean {
      if (!AdblockBridge.isAuthUrl(currentPageUrl)) return false
      val transport = resultMsg?.obj as? WebView.WebViewTransport ?: return false
      return openAuthPopup(transport, resultMsg)
    }

    override fun onCloseWindow(window: WebView) {
      if (window == popupWebView) {
        closeAuthPopup()
      } else {
        delegate?.onCloseWindow(window) ?: super.onCloseWindow(window)
      }
    }

    override fun onPermissionRequest(request: PermissionRequest) {
      val origin = request.origin
      val protectedMedia = request.resources?.filter {
        it == PermissionRequest.RESOURCE_PROTECTED_MEDIA_ID
      }.orEmpty()
      // Grant Widevine DRM only for Spotify's player origin so EME audio playback works on Android WebView.
      if (
        protectedMedia.isNotEmpty() &&
        origin?.scheme.equals("https", ignoreCase = true) &&
        origin?.host.equals("open.spotify.com", ignoreCase = true)
      ) {
        request.grant(protectedMedia.toTypedArray())
        return
      }
      delegate?.onPermissionRequest(request) ?: super.onPermissionRequest(request)
    }

    override fun onShowCustomView(view: View, callback: CustomViewCallback) {
      delegate?.onShowCustomView(view, callback) ?: super.onShowCustomView(view, callback)
    }

    override fun onHideCustomView() {
      delegate?.onHideCustomView() ?: super.onHideCustomView()
    }

    override fun getDefaultVideoPoster(): Bitmap? {
      return delegate?.defaultVideoPoster ?: super.getDefaultVideoPoster()
    }

    override fun onJsAlert(view: WebView, url: String, message: String, result: JsResult): Boolean {
      return delegate?.onJsAlert(view, url, message, result) ?: super.onJsAlert(view, url, message, result)
    }

    override fun onJsConfirm(view: WebView, url: String, message: String, result: JsResult): Boolean {
      return delegate?.onJsConfirm(view, url, message, result) ?: super.onJsConfirm(view, url, message, result)
    }

    override fun onJsPrompt(
      view: WebView,
      url: String,
      message: String,
      defaultValue: String,
      result: JsPromptResult,
    ): Boolean {
      return delegate?.onJsPrompt(view, url, message, defaultValue, result)
        ?: super.onJsPrompt(view, url, message, defaultValue, result)
    }

    override fun onGeolocationPermissionsShowPrompt(
      origin: String,
      callback: GeolocationPermissions.Callback,
    ) {
      delegate?.onGeolocationPermissionsShowPrompt(origin, callback)
        ?: super.onGeolocationPermissionsShowPrompt(origin, callback)
    }

    override fun onShowFileChooser(
      webView: WebView,
      filePathCallback: ValueCallback<Array<android.net.Uri>>,
      fileChooserParams: FileChooserParams,
    ): Boolean {
      return delegate?.onShowFileChooser(webView, filePathCallback, fileChooserParams)
        ?: super.onShowFileChooser(webView, filePathCallback, fileChooserParams)
    }

    override fun onConsoleMessage(consoleMessage: ConsoleMessage): Boolean {
      return delegate?.onConsoleMessage(consoleMessage) ?: super.onConsoleMessage(consoleMessage)
    }

    override fun onReceivedTitle(view: WebView, title: String) {
      delegate?.onReceivedTitle(view, title) ?: super.onReceivedTitle(view, title)
    }
  }

  private inner class AdblockWebViewClient(
    private val delegate: WebViewClient,
  ) : WebViewClient() {
    override fun shouldInterceptRequest(
      view: WebView,
      request: WebResourceRequest,
    ): WebResourceResponse? {
      if (request.isForMainFrame) {
        currentPageUrl = request.url.toString()
      }
      return interceptIfBlocked(request) ?: delegate.shouldInterceptRequest(view, request)
    }

    override fun shouldOverrideUrlLoading(
      view: WebView,
      request: WebResourceRequest,
    ): Boolean {
      // Allow HTTPS/HTTP/about subframe navigations (e.g., reCAPTCHA and OAuth iframes);
      // Rust's on_navigation allowlist is only for top-level pages.
      if (!request.isForMainFrame) {
        val scheme = request.url.scheme?.lowercase()
        return scheme != "https" && scheme != "http" && scheme != "about"
      }
      val target = request.url.toString()
      if (AdblockBridge.isAuthUrl(target)) {
        openAuthWebView(target)
        return true
      }
      return delegate.shouldOverrideUrlLoading(view, request)
    }

    override fun onPageStarted(view: WebView, url: String, favicon: Bitmap?) {
      if (AdblockBridge.isAuthUrl(url)) {
        view.stopLoading()
        openAuthWebView(url)
        return
      }
      currentPageUrl = url
      updateSessionImportButton(url)
      delegate.onPageStarted(view, url, favicon)
    }

    override fun onPageFinished(view: WebView, url: String) {
      currentPageUrl = url
      if (url.startsWith(SPOTIFY_HOME_URL)) {
        CookieManager.getInstance().flush()
      }
      updateSessionImportButton(url)
      delegate.onPageFinished(view, url)
    }

    override fun doUpdateVisitedHistory(view: WebView, url: String, isReload: Boolean) {
      delegate.doUpdateVisitedHistory(view, url, isReload)
    }

    override fun onReceivedError(
      view: WebView,
      request: WebResourceRequest,
      error: WebResourceError,
    ) {
      delegate.onReceivedError(view, request, error)
    }

    override fun onReceivedHttpError(
      view: WebView,
      request: WebResourceRequest,
      errorResponse: WebResourceResponse,
    ) {
      delegate.onReceivedHttpError(view, request, errorResponse)
    }

    override fun onReceivedSslError(
      view: WebView,
      handler: SslErrorHandler,
      error: SslError,
    ) {
      delegate.onReceivedSslError(view, handler, error)
    }

    override fun onLoadResource(view: WebView, url: String) {
      delegate.onLoadResource(view, url)
    }

    override fun onPageCommitVisible(view: WebView, url: String) {
      delegate.onPageCommitVisible(view, url)
    }

    override fun onRenderProcessGone(
      view: WebView,
      detail: RenderProcessGoneDetail,
    ): Boolean {
      return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
        delegate.onRenderProcessGone(view, detail)
      } else {
        super.onRenderProcessGone(view, detail)
      }
    }
  }
}

private val SESSION_COOKIE_VALUE_RE = Regex("^[A-Za-z0-9._~:%+=-]+$")

private fun parseSpotifySessionCookies(raw: String): List<Pair<String, String>>? {
  val trimmed = raw.trim()
  if (trimmed.isEmpty() || trimmed.contains('\r') || trimmed.contains('\n')) return null

  val parsed = mutableMapOf<String, String>()
  if (trimmed.contains('=')) {
    for (part in trimmed.split(';')) {
      val kv = part.trim()
      if (kv.isEmpty()) continue
      val eq = kv.indexOf('=')
      if (eq <= 0) continue
      val name = kv.substring(0, eq).trim()
      val value = kv.substring(eq + 1).trim()
      if (name == "sp_dc" || name == "sp_key") {
        parsed[name] = value
      }
    }
  } else {
    parsed["sp_dc"] = trimmed
  }

  val dc = parsed["sp_dc"] ?: return null
  if (dc.length !in 20..1024 || !SESSION_COOKIE_VALUE_RE.matches(dc)) return null

  val out = mutableListOf("sp_dc" to dc)
  val key = parsed["sp_key"]
  if (key != null) {
    if (key.length !in 8..512 || !SESSION_COOKIE_VALUE_RE.matches(key)) return null
    out.add("sp_key" to key)
  }
  return out
}

private fun findHeader(headers: Map<String, String>?, name: String): String? {
  if (headers.isNullOrEmpty()) return null
  return headers.entries.firstOrNull { it.key.equals(name, ignoreCase = true) }?.value
}

private fun parseByteRange(header: String, total: Int): Pair<Int, Int>? {
  if (total <= 0) return null
  val trimmed = header.trim()
  if (!trimmed.startsWith("bytes=")) return null
  val spec = trimmed.removePrefix("bytes=").substringBefore(',').trim()
  val dash = spec.indexOf('-')
  if (dash < 0) return null
  val startStr = spec.substring(0, dash).trim()
  val endStr = spec.substring(dash + 1).trim()
  val last = total - 1
  if (startStr.isEmpty()) {
    val suffix = endStr.toIntOrNull() ?: return null
    if (suffix <= 0) return null
    return Pair((total - suffix).coerceAtLeast(0), last)
  }
  val start = startStr.toIntOrNull() ?: return null
  if (start !in 0..last) return null
  val end = if (endStr.isEmpty()) last else (endStr.toIntOrNull() ?: return null).coerceAtMost(last)
  return if (start <= end) Pair(start, end) else null
}

private fun parseLongByteRange(header: String, total: Long): Pair<Long, Long>? {
  if (total <= 0L) return null
  val trimmed = header.trim()
  if (!trimmed.startsWith("bytes=")) return null
  val spec = trimmed.removePrefix("bytes=").substringBefore(',').trim()
  val dash = spec.indexOf('-')
  if (dash < 0) return null
  val startStr = spec.substring(0, dash).trim()
  val endStr = spec.substring(dash + 1).trim()
  val last = total - 1L
  if (startStr.isEmpty()) {
    val suffix = endStr.toLongOrNull() ?: return null
    if (suffix <= 0L) return null
    return Pair((total - suffix).coerceAtLeast(0L), last)
  }
  val start = startStr.toLongOrNull() ?: return null
  if (start !in 0L..last) return null
  val end = if (endStr.isEmpty()) last else (endStr.toLongOrNull() ?: return null).coerceAtMost(last)
  return if (start <= end) Pair(start, end) else null
}

private fun inferResourceType(request: WebResourceRequest, headers: Map<String, String>?): String {
  if (request.isForMainFrame) return "document"

  when (findHeader(headers, "Sec-Fetch-Dest")?.lowercase()) {
    "document" -> return "document"
    "iframe", "frame", "embed", "object" -> return "sub_frame"
    "script", "worker", "sharedworker", "serviceworker" -> return "script"
    "style" -> return "stylesheet"
    "image" -> return "image"
    "font" -> return "font"
    "audio", "video" -> return "media"
    "empty" -> return "xmlhttprequest"
  }

  val accept = findHeader(headers, "Accept")?.lowercase().orEmpty()
  if (accept.contains("text/css")) return "stylesheet"
  if (accept.contains("javascript")) return "script"
  if (accept.contains("image/")) return "image"
  if (accept.contains("font/")) return "font"
  if (accept.contains("audio/") || accept.contains("video/")) return "media"

  val path = request.url.path?.lowercase().orEmpty()
  return when {
    path.endsWith(".css") -> "stylesheet"
    path.endsWith(".js") || path.endsWith(".mjs") -> "script"
    path.endsWith(".png") || path.endsWith(".jpg") || path.endsWith(".jpeg") ||
      path.endsWith(".webp") || path.endsWith(".gif") || path.endsWith(".svg") ||
      path.endsWith(".ico") -> "image"
    path.endsWith(".woff2") || path.endsWith(".woff") ||
      path.endsWith(".ttf") || path.endsWith(".otf") -> "font"
    path.endsWith(".mp3") || path.endsWith(".mp4") || path.endsWith(".m4a") ||
      path.endsWith(".ogg") || path.endsWith(".webm") || path.endsWith(".m3u8") -> "media"
    else -> "xmlhttprequest"
  }
}
