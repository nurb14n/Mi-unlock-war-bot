package id.miwar.login

import android.content.Context
import android.content.SharedPreferences
import android.util.Base64
import androidx.core.content.edit
import org.json.JSONObject
import java.security.MessageDigest
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/** Penyimpanan sesi Mi di SharedPreferences privat aplikasi. */
object SessionPrefs {
    private const val FILE = "miwar_session"
    private const val USER_ID = "user_id"
    private const val PASS_TOKEN = "pass_token"
    private const val DEVICE_ID = "device_id"
    private const val AUTH_TOKEN = "auth_token"
    private const val CLIENT_EMAIL = "client_email"
    private const val ACCOUNT_HINT = "account_hint"

    private fun prefs(context: Context): SharedPreferences =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    fun save(context: Context, session: PassTokenSession) {
        prefs(context).edit {
            putString(USER_ID, session.userId)
            putString(PASS_TOKEN, session.passToken)
            putString(DEVICE_ID, session.deviceId)
        }
    }

    fun load(context: Context): PassTokenSession? {
        val prefs = prefs(context)
        val userId = prefs.getString(USER_ID, null) ?: return null
        val passToken = prefs.getString(PASS_TOKEN, null) ?: return null
        val deviceId = prefs.getString(DEVICE_ID, null) ?: return null
        return PassTokenSession(userId, passToken, deviceId)
    }

    /** Hapus sesi Mi saja; login klien tetap tersimpan. */
    fun clear(context: Context) {
        prefs(context).edit {
            remove(USER_ID)
            remove(PASS_TOKEN)
            remove(DEVICE_ID)
            remove(ACCOUNT_HINT)
        }
    }

    /** Email/nomor HP yang dipakai login Mi, untuk label akun di server. */
    fun saveHint(context: Context, hint: String) {
        prefs(context).edit { putString(ACCOUNT_HINT, hint) }
    }

    fun accountHint(context: Context): String =
        prefs(context).getString(ACCOUNT_HINT, "").orEmpty()

    fun authToken(context: Context): String =
        prefs(context).getString(AUTH_TOKEN, "").orEmpty()

    fun clientEmail(context: Context): String =
        prefs(context).getString(CLIENT_EMAIL, "").orEmpty()

    fun saveAuth(context: Context, token: String, email: String) {
        prefs(context).edit {
            putString(AUTH_TOKEN, token)
            putString(CLIENT_EMAIL, email)
        }
    }

    fun clearAuth(context: Context) {
        prefs(context).edit {
            remove(AUTH_TOKEN)
            remove(CLIENT_EMAIL)
        }
    }
}

/**
 * Format pesan yang diterima bot: MISESSION:<pair_id>:<base64>.
 * Ciphertext: [versi 1][nonce 12][AES-GCM].
 */
object SessionCrypto {
    private const val VERSION: Byte = 1
    private const val KEY_CONTEXT = "miwar-pair:v1:"
    private const val PAIR_ID_LENGTH = 6

    fun normalizeCode(code: String): String =
        code.filter { it in 'A'..'Z' || it in 'a'..'z' || it in '0'..'9' }.uppercase()

    fun pairId(pairingCode: String): String =
        normalizeCode(pairingCode).take(PAIR_ID_LENGTH)

    /** Payload base64 untuk POST /v1/session. */
    fun encryptPayload(
        pairingCode: String,
        session: PassTokenSession,
        serviceCookies: Map<String, String>,
        accountHint: String = "",
    ): String {
        val normalized = normalizeCode(pairingCode)
        require(normalized.length > PAIR_ID_LENGTH) { "Kode pairing tidak valid" }

        val sessionJson = JSONObject()
            .put("user_id", session.userId)
            .put("pass_token", session.passToken)
            .put("device_id", session.deviceId)

        val bundle = JSONObject()
            .put("session", sessionJson)
            .put("service_cookies", JSONObject(serviceCookies))
            .put("service_obtained_at_ms", System.currentTimeMillis())
        if (accountHint.isNotBlank()) {
            bundle.put("account_hint", accountHint.trim())
        }

        val key = MessageDigest.getInstance("SHA-256")
            .digest((KEY_CONTEXT + normalized).toByteArray())
        val nonce = ByteArray(12)
        SecureRandom().nextBytes(nonce)

        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(
            Cipher.ENCRYPT_MODE,
            SecretKeySpec(key, "AES"),
            GCMParameterSpec(128, nonce),
        )
        val ciphertext = cipher.doFinal(bundle.toString().toByteArray())

        val payload = ByteArray(1 + nonce.size + ciphertext.size)
        payload[0] = VERSION
        System.arraycopy(nonce, 0, payload, 1, nonce.size)
        System.arraycopy(ciphertext, 0, payload, 1 + nonce.size, ciphertext.size)

        return Base64.encodeToString(payload, Base64.NO_WRAP)
    }
}
