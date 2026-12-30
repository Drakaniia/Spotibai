package com.spotibai.ytm

import android.content.Context
import android.graphics.Color
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge

class LoginActivity : TauriActivity() {
  private val handler = Handler(Looper.getMainLooper())
  private var initialCookie: String? = null

  // Rust's win.close() does not finish this activity, so it stays on YouTube Music.
  // Finish once Rust stores a new session cookie (same prefs/key as SecureStorePlugin / auth.rs).
  private val watchSession = object : Runnable {
    override fun run() {
      if (storedCookie() != initialCookie) {
        finish()
        return
      }
      handler.postDelayed(this, 500)
    }
  }

  private fun storedCookie(): String? =
    applicationContext
      .getSharedPreferences("spotibai_secure_store", Context.MODE_PRIVATE)
      .getString("ytm_session_cookie", null)

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge(
      statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
      navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
    )
    super.onCreate(savedInstanceState)
    initialCookie = storedCookie()
    handler.postDelayed(watchSession, 500)
  }

  override fun onDestroy() {
    handler.removeCallbacks(watchSession)
    super.onDestroy()
  }
}
