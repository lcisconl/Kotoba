package app.kotoba.client

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import android.util.Log
import app.kotoba.core.SecureStore
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * [SecureStore] for the Rust core: values are encrypted with an AES-256-GCM key that never
 * leaves the Android Keystore and stored as Base64 in private SharedPreferences.
 * A value that cannot be decrypted (key lost after a backup restore) reads as absent.
 */
class KeystoreSecureStore(context: Context) : SecureStore {
    private val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    private fun key(): SecretKey {
        val ks = KeyStore.getInstance(ANDROID_KEYSTORE).apply { load(null) }
        (ks.getEntry(ALIAS, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, ANDROID_KEYSTORE)
        gen.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return gen.generateKey()
    }

    @Synchronized
    override fun get(key: String): String? {
        val stored = prefs.getString(key, null) ?: return null
        return try {
            val raw = Base64.decode(stored, Base64.NO_WRAP)
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, raw, 0, IV_LEN))
            String(cipher.doFinal(raw, IV_LEN, raw.size - IV_LEN), Charsets.UTF_8)
        } catch (e: Throwable) {
            Log.w(TAG, "cannot decrypt $key; dropping it", e)
            runCatching { prefs.edit().remove(key).commit() }
            null
        }
    }

    // SecureStore methods must never throw: an exception crossing into Rust panics the core.
    // Writes use commit() so a rotated refresh token is on disk before the core continues (the
    // server has already retired the old one; a stale token on disk would revoke the session).

    @Synchronized
    override fun set(key: String, value: String) {
        try {
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.ENCRYPT_MODE, key())
            val sealed = cipher.iv + cipher.doFinal(value.toByteArray(Charsets.UTF_8))
            if (!prefs.edit().putString(key, Base64.encodeToString(sealed, Base64.NO_WRAP)).commit()) {
                Log.w(TAG, "cannot persist $key")
            }
        } catch (e: Throwable) {
            Log.e(TAG, "cannot encrypt $key", e)
        }
    }

    @Synchronized
    override fun delete(key: String) {
        try {
            prefs.edit().remove(key).commit()
        } catch (e: Throwable) {
            Log.e(TAG, "cannot delete $key", e)
        }
    }

    private companion object {
        const val TAG = "KotobaSecureStore"
        const val PREFS = "kotoba_secure"
        const val ANDROID_KEYSTORE = "AndroidKeyStore"
        const val ALIAS = "kotoba.tokens"
        const val TRANSFORMATION = "AES/GCM/NoPadding"
        const val IV_LEN = 12
    }
}
