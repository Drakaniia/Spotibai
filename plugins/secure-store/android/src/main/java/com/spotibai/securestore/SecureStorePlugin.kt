package com.spotibai.securestore

import android.app.Activity
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import android.webkit.CookieManager
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

@InvokeArg
class KeyArgs {
    var key: String = ""
}

@InvokeArg
class SetArgs {
    var key: String = ""
    var value: String = ""
}

@InvokeArg
class UrlArgs {
    var url: String = ""
}

@TauriPlugin
class SecureStorePlugin(private val activity: Activity) : Plugin(activity) {
    private val mainHandler = Handler(Looper.getMainLooper())
    private val lock = Any()

    private val prefs by lazy {
        activity.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
    }

    private fun masterKey(): SecretKey {
        val ks = KeyStore.getInstance(ANDROID_KEYSTORE).apply { load(null) }
        (ks.getKey(KEY_ALIAS, null) as? SecretKey)?.let { return it }
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, ANDROID_KEYSTORE)
        val spec = KeyGenParameterSpec.Builder(
            KEY_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        gen.init(spec)
        return gen.generateKey()
    }

    private fun encrypt(plaintext: String): String {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, masterKey())
        val iv = cipher.iv
        val ct = cipher.doFinal(plaintext.toByteArray(Charsets.UTF_8))
        val combined = ByteArray(iv.size + ct.size)
        System.arraycopy(iv, 0, combined, 0, iv.size)
        System.arraycopy(ct, 0, combined, iv.size, ct.size)
        return Base64.encodeToString(combined, Base64.NO_WRAP)
    }

    private fun decrypt(encoded: String): String {
        val combined = Base64.decode(encoded, Base64.NO_WRAP)
        require(combined.size > GCM_IV_BYTES) { "corrupted ciphertext" }
        val iv = combined.copyOfRange(0, GCM_IV_BYTES)
        val ct = combined.copyOfRange(GCM_IV_BYTES, combined.size)
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.DECRYPT_MODE, masterKey(), GCMParameterSpec(GCM_TAG_BITS, iv))
        return String(cipher.doFinal(ct), Charsets.UTF_8)
    }

    @Command
    fun get(invoke: Invoke) {
        val args = invoke.parseArgs(KeyArgs::class.java)
        if (args.key.isBlank()) {
            invoke.reject("key is required")
            return
        }
        synchronized(lock) {
            val encoded = prefs.getString(args.key, null)
            val result = JSObject()
            if (encoded == null) {
                result.put("value", null)
                invoke.resolve(result)
                return
            }
            try {
                result.put("value", decrypt(encoded))
            } catch (_: Throwable) {
                // Key invalidated or entry corrupted: drop it rather than failing startup.
                prefs.edit().remove(args.key).commit()
                result.put("value", null)
            }
            invoke.resolve(result)
        }
    }

    @Command
    fun set(invoke: Invoke) {
        val args = invoke.parseArgs(SetArgs::class.java)
        if (args.key.isBlank()) {
            invoke.reject("key is required")
            return
        }
        synchronized(lock) {
            try {
                val encoded = encrypt(args.value)
                val ok = prefs.edit().putString(args.key, encoded).commit()
                if (!ok) {
                    invoke.reject("failed to commit secure store entry")
                    return
                }
                invoke.resolve(JSObject())
            } catch (t: Throwable) {
                invoke.reject("secure store encrypt failed: ${t.javaClass.simpleName}")
            }
        }
    }

    @Command
    fun delete(invoke: Invoke) {
        val args = invoke.parseArgs(KeyArgs::class.java)
        if (args.key.isBlank()) {
            invoke.reject("key is required")
            return
        }
        synchronized(lock) {
            prefs.edit().remove(args.key).commit()
            invoke.resolve(JSObject())
        }
    }

    @Command
    fun clearWebviewCookies(invoke: Invoke) {
        mainHandler.post {
            try {
                val cm = CookieManager.getInstance()
                cm.removeAllCookies {
                    cm.flush()
                    invoke.resolve(JSObject())
                }
            } catch (t: Throwable) {
                invoke.reject("clearWebviewCookies failed: ${t.javaClass.simpleName}")
            }
        }
    }

    @Command
    fun getWebviewCookie(invoke: Invoke) {
        val args = invoke.parseArgs(UrlArgs::class.java)
        if (args.url.isBlank()) {
            invoke.reject("url is required")
            return
        }
        mainHandler.post {
            try {
                val cm = CookieManager.getInstance()
                cm.flush()
                val cookie = cm.getCookie(args.url)
                val result = JSObject()
                result.put("value", cookie)
                invoke.resolve(result)
            } catch (t: Throwable) {
                invoke.reject("getWebviewCookie failed: ${t.javaClass.simpleName}")
            }
        }
    }

    companion object {
        private const val ANDROID_KEYSTORE = "AndroidKeyStore"
        private const val KEY_ALIAS = "com.spotibai.securestore.master_key"
        private const val PREFS_NAME = "spotibai_secure_store"
        private const val TRANSFORMATION = "AES/GCM/NoPadding"
        private const val GCM_IV_BYTES = 12
        private const val GCM_TAG_BITS = 128
    }
}
