package ch.homy.photos

import android.content.Context
import android.content.SharedPreferences
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey
import org.json.JSONObject
import java.io.File

/** Where the phone backs up to. */
data class BackupConfig(
    val serverUrl: String,
    val token: String,
    val deviceId: String,
    val wifiOnly: Boolean,
    val chargingOnly: Boolean,
)

/** The config in encrypted preferences (never in the web view's storage); the cache in a file. */
object Store {
    private fun prefs(ctx: Context): SharedPreferences {
        val key = MasterKey.Builder(ctx).setKeyScheme(MasterKey.KeyScheme.AES256_GCM).build()
        return EncryptedSharedPreferences.create(
            ctx, "homy_photos", key,
            EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
            EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
        )
    }

    fun loadConfig(ctx: Context): BackupConfig? {
        val p = prefs(ctx)
        val url = p.getString("serverUrl", null) ?: return null
        return BackupConfig(
            url, p.getString("token", "")!!, p.getString("deviceId", "")!!,
            p.getBoolean("wifiOnly", true), p.getBoolean("chargingOnly", false),
        )
    }

    fun saveConfig(ctx: Context, c: BackupConfig?) {
        val e = prefs(ctx).edit().clear()
        if (c != null) {
            e.putString("serverUrl", c.serverUrl).putString("token", c.token)
                .putString("deviceId", c.deviceId).putBoolean("wifiOnly", c.wifiOnly)
                .putBoolean("chargingOnly", c.chargingOnly)
        }
        e.apply()
    }

    /** The device this phone last backed up as, kept when backup is turned off. */
    fun lastDeviceId(ctx: Context): String? =
        ctx.getSharedPreferences("homy_photos_state", Context.MODE_PRIVATE).getString("lastDevice", null)

    fun setLastDeviceId(ctx: Context, id: String) {
        ctx.getSharedPreferences("homy_photos_state", Context.MODE_PRIVATE).edit().putString("lastDevice", id).apply()
    }

    private fun cacheFile(ctx: Context) = File(ctx.filesDir, "homy-photos-cache.json")

    fun loadCache(ctx: Context): MutableMap<String, CacheEntry> {
        val out = HashMap<String, CacheEntry>()
        val f = cacheFile(ctx)
        if (!f.exists()) return out
        val json = runCatching { JSONObject(f.readText()) }.getOrNull() ?: return out
        for (k in json.keys()) {
            val o = json.getJSONObject(k)
            out[k] = CacheEntry(
                o.getLong("modified"), o.optString("sha256").ifEmpty { null },
                o.optBoolean("done"), o.optString("upload").ifEmpty { null },
            )
        }
        return out
    }

    fun saveCache(ctx: Context, cache: Map<String, CacheEntry>) {
        val json = JSONObject()
        for ((k, c) in cache) {
            json.put(k, JSONObject().put("modified", c.modified).put("sha256", c.sha256 ?: "")
                .put("done", c.done).put("upload", c.upload ?: ""))
        }
        val tmp = File(ctx.filesDir, "homy-photos-cache.json.tmp")
        tmp.writeText(json.toString())
        tmp.renameTo(cacheFile(ctx))
    }

    fun clearCache(ctx: Context) {
        cacheFile(ctx).delete()
    }
}
