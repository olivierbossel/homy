package ch.homy.photos

import android.content.Context
import org.json.JSONObject
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone
import java.util.concurrent.atomic.AtomicBoolean

/** How a backup run stands, for the app's progress panel. */
data class BackupStatus(
    val running: Boolean = false,
    /** `idle`, `scanning`, `uploading` or `done`. */
    val phase: String = "idle",
    val total: Int = 0,
    val done: Int = 0,
    val failed: Int = 0,
    val lastRun: String? = null,
    val lastError: String? = null,
)

/**
 * Backs up the enabled folders: lists what changed, asks Homy what it has, sends the rest in
 * resumable chunks. One run at a time, in the app or in the background worker.
 */
object Engine {
    @Volatile var status = BackupStatus()
        private set
    private val busy = AtomicBoolean(false)
    @Volatile private var cancelled = false

    private fun iso(ms: Long): String {
        val f = SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss'Z'", Locale.US)
        f.timeZone = TimeZone.getTimeZone("UTC")
        return f.format(Date(ms))
    }

    /** Start a run on its own thread; false when one is going or backup isn't set up. */
    fun start(ctx: Context, force: Boolean): Boolean {
        if (busy.get() || Store.loadConfig(ctx.applicationContext) == null) return false
        Thread { run(ctx.applicationContext, force) }.start()
        return true
    }

    fun cancel() {
        cancelled = true
    }

    /** Run a backup here (the worker's thread). */
    fun run(ctx: Context, @Suppress("UNUSED_PARAMETER") force: Boolean) {
        if (!busy.compareAndSet(false, true)) return
        cancelled = false
        val config = Store.loadConfig(ctx)
        if (config == null) {
            busy.set(false)
            return
        }
        status = BackupStatus(running = true, phase = "scanning", lastRun = status.lastRun)
        val api = Api(config)
        val cache = Store.loadCache(ctx)
        var failed = 0
        var error: String? = null
        try {
            val settings = api.device()
            val folders = api.folders()
            val assets = Library.assets(ctx, folders.filter { it.enabled }.map { it.folderId })
            val work = Plan.work(assets, folders, settings, cache)
            status = status.copy(total = work.size, phase = "uploading")
            api.report(work.size, 0, false)
            var i = 0
            while (i < work.size && !cancelled) {
                val batch = work.subList(i, minOf(i + Plan.BATCH_SIZE, work.size))
                i += batch.size
                val hashes = ArrayList<Triple<String, String, String>>()
                for (item in batch) {
                    val c = cache[item.key]
                    val sha = if (c?.sha256 != null && c.modified == item.asset.modified) c.sha256 else try {
                        Library.sha256(ctx, item.asset.localId).also {
                            cache[item.key] = CacheEntry(item.asset.modified, it, upload = c?.upload)
                        }
                    } catch (e: Exception) {
                        failed++
                        null
                    }
                    if (sha != null) hashes.add(Triple(item.asset.localId, item.version, sha))
                }
                val states = api.check(hashes)
                for (item in batch) {
                    if (cancelled) break
                    val entry = cache[item.key] ?: continue
                    val state = states[item.key] ?: continue
                    if (Plan.isDone(state)) {
                        cache[item.key] = entry.copy(done = true, upload = null)
                    } else {
                        try {
                            send(ctx, api, item, entry.sha256!!, cache)
                            cache[item.key] = cache[item.key]!!.copy(done = true, upload = null)
                        } catch (e: Exception) {
                            failed++
                            error = e.message
                        }
                    }
                    status = status.copy(done = status.done + 1, failed = failed, lastError = error)
                }
                Store.saveCache(ctx, cache)
                api.report(work.size - i, failed, false)
            }
            api.report(0, failed, !cancelled)
            status = status.copy(phase = if (cancelled) "idle" else "done")
        } catch (e: Exception) {
            Store.saveCache(ctx, cache)
            status = status.copy(phase = "idle", lastError = e.message)
        } finally {
            status = status.copy(running = false, lastRun = iso(System.currentTimeMillis()))
            busy.set(false)
        }
    }

    /** Send one version through a resumable upload (resuming one left from an earlier run). */
    private fun send(ctx: Context, api: Api, item: WorkItem, sha: String, cache: MutableMap<String, CacheEntry>) {
        val meta = Library.meta(ctx, item.asset.localId)
        val size = Library.size(ctx, item.asset.localId)
        var id = cache[item.key]?.upload
        var offset = id?.let { api.uploadOffset(it) }
        if (offset == null) {
            id = api.openUpload(meta.filename, meta.mime, size, sha)
            cache[item.key] = cache[item.key]!!.copy(upload = id)
            Store.saveCache(ctx, cache)
            offset = 0L
        }
        var attempts = 0
        while (offset!! < size) {
            if (cancelled) throw InterruptedException("cancelled")
            val len = minOf(Plan.CHUNK_SIZE.toLong(), size - offset).toInt()
            val data = Library.read(ctx, item.asset.localId, offset, len)
            offset = try {
                api.sendChunk(id!!, offset, data).also { attempts = 0 }
            } catch (e: java.io.IOException) {
                if (e is ApiException || attempts >= 3) throw e
                attempts++
                Thread.sleep(attempts * 2000L)
                api.uploadOffset(id!!) ?: throw e
            }
        }
        val body = JSONObject().put("upload_id", id).put("local_id", item.asset.localId)
            .put("version", item.version).put("folder_id", item.folderId).put("sort", item.sort)
        item.asset.taken?.let { body.put("taken_at", iso(it)) }
        if (item.version == "motion") body.put("motion_of", item.asset.localId)
        api.addAsset(body)
    }
}
