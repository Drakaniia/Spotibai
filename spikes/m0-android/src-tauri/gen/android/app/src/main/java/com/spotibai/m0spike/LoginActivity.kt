package com.spotibai.m0spike

import android.os.Bundle
import androidx.activity.enableEdgeToEdge

class LoginActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
  }
}
