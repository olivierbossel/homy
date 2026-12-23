package ch.homy.calendar

import android.content.Context
import android.content.SharedPreferences
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey

/** Where the account syncs to and how it signs in. */
data class SyncConfig(val serverUrl: String, val username: String, val password: String)

/** The config in encrypted preferences, never in the web view's storage. */
object Store {
    private fun prefs(ctx: Context): SharedPreferences {
        val key = MasterKey.Builder(ctx).setKeyScheme(MasterKey.KeyScheme.AES256_GCM).build()
        return EncryptedSharedPreferences.create(
            ctx, "homy_calendar", key,
            EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
            EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
        )
    }

    fun load(ctx: Context): SyncConfig? {
        val p = prefs(ctx)
        val url = p.getString("serverUrl", null) ?: return null
        return SyncConfig(url, p.getString("username", "")!!, p.getString("password", "")!!)
    }

    fun save(ctx: Context, c: SyncConfig?) {
        val e = prefs(ctx).edit().clear()
        if (c != null) {
            e.putString("serverUrl", c.serverUrl).putString("username", c.username)
                .putString("password", c.password)
        }
        e.apply()
    }

    private fun state(ctx: Context) = ctx.getSharedPreferences("homy_calendar_state", Context.MODE_PRIVATE)

    fun lastSync(ctx: Context): Long = state(ctx).getLong("lastSync", 0)
    fun lastError(ctx: Context): String? = state(ctx).getString("lastError", null)

    fun recordSync(ctx: Context, error: String?) {
        val e = state(ctx).edit().putString("lastError", error)
        if (error == null) e.putLong("lastSync", System.currentTimeMillis())
        e.apply()
    }
}
