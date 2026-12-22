package ch.homy.photos

import org.json.JSONArray
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL

class ApiException(val status: Int, message: String) : IOException("$status: $message")

/** The few Homy endpoints Phone backup uses. */
class Api(private val config: BackupConfig) {
    private fun open(method: String, path: String): HttpURLConnection {
        val base = config.serverUrl.trimEnd('/')
        val c = URL(base + path).openConnection() as HttpURLConnection
        // Android's HttpURLConnection (OkHttp inside) takes PATCH.
        c.requestMethod = method
        c.setRequestProperty("Authorization", "Bearer ${config.token}")
        c.connectTimeout = 30_000
        c.readTimeout = 120_000
        return c
    }

    private fun send(
        method: String, path: String, json: Any? = null, body: ByteArray? = null,
        headers: Map<String, String> = emptyMap(), accept: Set<Int> = setOf(200, 201, 204),
    ): Pair<Int, String> {
        val c = open(method, path)
        try {
            for ((k, v) in headers) c.setRequestProperty(k, v)
            val bytes = when {
                json != null -> { c.setRequestProperty("Content-Type", "application/json"); json.toString().toByteArray() }
                body != null -> { c.setRequestProperty("Content-Type", "application/octet-stream"); body }
                else -> null
            }
            if (bytes != null) {
                c.doOutput = true
                c.setFixedLengthStreamingMode(bytes.size)
                c.outputStream.use { it.write(bytes) }
            }
            val status = c.responseCode
            val text = (if (status < 400) c.inputStream else c.errorStream)?.bufferedReader()?.use { it.readText() } ?: ""
            if (status !in accept) {
                val msg = runCatching { JSONObject(text).getJSONObject("error").getString("message") }.getOrNull()
                throw ApiException(status, msg ?: "request failed")
            }
            return status to text
        } finally {
            c.disconnect()
        }
    }

    fun device(): BackupSettings {
        val s = JSONObject(send("GET", "/api/devices/${config.deviceId}").second).optJSONObject("settings")
            ?: return BackupSettings()
        return BackupSettings(
            s.optBoolean("wifi_only", true), s.optBoolean("charging_only", false),
            EditedVersions.of(s.optString("edited")), s.optBoolean("smart_sort", true),
            s.optBoolean("videos", true),
        )
    }

    fun folders(): List<FolderRule> {
        val a = JSONArray(send("GET", "/api/devices/${config.deviceId}/folders").second)
        return (0 until a.length()).map {
            val o = a.getJSONObject(it)
            FolderRule(o.getString("folder_id"), o.getString("name"), o.getBoolean("enabled"))
        }
    }

    /** Statuses by `localId|version`. */
    fun check(items: List<Triple<String, String, String>>): Map<String, String> {
        val assets = JSONArray()
        for ((id, v, sha) in items) assets.put(JSONObject().put("local_id", id).put("version", v).put("sha256", sha))
        val res = JSONObject(send("POST", "/api/devices/${config.deviceId}/assets/check", JSONObject().put("assets", assets)).second)
        val out = HashMap<String, String>()
        val list = res.getJSONArray("items")
        for (i in 0 until list.length()) {
            val o = list.getJSONObject(i)
            out[Plan.key(o.getString("local_id"), o.getString("version"))] = o.getString("status")
        }
        return out
    }

    fun openUpload(filename: String, mime: String?, size: Long, sha256: String): String {
        val body = JSONObject().put("filename", filename).put("size", size).put("sha256", sha256)
        if (mime != null) body.put("mime", mime)
        return JSONObject(send("POST", "/api/uploads", body).second).getString("id")
    }

    /** Where an upload stands, or null when it is gone. */
    fun uploadOffset(id: String): Long? {
        val (status, text) = send("GET", "/api/uploads/$id", accept = setOf(200, 404))
        return if (status == 404) null else JSONObject(text).getLong("offset")
    }

    /** Send a chunk; on a wrong offset, the offset the server is at. */
    fun sendChunk(id: String, offset: Long, data: ByteArray): Long {
        val (status, text) = send(
            "PATCH", "/api/uploads/$id", body = data,
            headers = mapOf("Upload-Offset" to offset.toString()), accept = setOf(200, 409),
        )
        if (status == 409) return uploadOffset(id) ?: throw ApiException(404, "upload expired")
        return JSONObject(text).getLong("offset")
    }

    fun addAsset(body: JSONObject) {
        send("POST", "/api/devices/${config.deviceId}/assets", body)
    }

    fun report(pending: Int, failed: Int, synced: Boolean) {
        runCatching {
            send("PATCH", "/api/devices/${config.deviceId}",
                JSONObject().put("pending", pending).put("failed", failed).put("synced", synced))
        }
    }
}
