package ch.homy.photos

import android.Manifest
import android.content.ContentUris
import android.content.Context
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import androidx.core.content.ContextCompat
import java.security.MessageDigest

/** The phone's photos and videos, through MediaStore. Folders are MediaStore buckets. */
object Library {
    data class Folder(val id: String, val name: String, val count: Int, val kind: String)
    data class Meta(val filename: String, val mime: String?, val size: Long)

    private val files: Uri = MediaStore.Files.getContentUri("external")
    private const val MEDIA = "(media_type = 1 OR media_type = 3)"

    fun folders(ctx: Context): List<Folder> {
        val counts = LinkedHashMap<String, Pair<String, Int>>()
        ctx.contentResolver.query(
            files, arrayOf("bucket_id", "bucket_display_name"), MEDIA, null, "date_modified DESC",
        )?.use { c ->
            while (c.moveToNext()) {
                val id = c.getString(0) ?: continue
                val name = c.getString(1) ?: "Photos"
                val prev = counts[id]
                counts[id] = name to ((prev?.second ?: 0) + 1)
            }
        }
        return counts.map { (id, v) ->
            Folder(id, v.first, v.second, if (v.first.equals("Camera", true)) "library" else "album")
        }
    }

    fun assets(ctx: Context, folderIds: List<String>): List<AssetInfo> {
        if (folderIds.isEmpty()) return emptyList()
        val byId = LinkedHashMap<String, AssetInfo>()
        val marks = folderIds.joinToString(",") { "?" }
        val cols = mutableListOf("_id", "bucket_id", "bucket_display_name", "date_modified", "datetaken", "media_type")
        if (Build.VERSION.SDK_INT >= 29) cols.add("relative_path")
        ctx.contentResolver.query(
            files, cols.toTypedArray(), "$MEDIA AND bucket_id IN ($marks)", folderIds.toTypedArray(),
            "datetaken ASC",
        )?.use { c ->
            while (c.moveToNext()) {
                val video = c.getInt(5) == 3
                val id = (if (video) "video:" else "image:") + c.getLong(0)
                val folder = c.getString(1)
                val path = if (cols.size > 6) c.getString(6) else null
                val taken = if (c.isNull(4)) null else c.getLong(4)
                byId[id] = AssetInfo(
                    localId = id, folderIds = listOf(folder), modified = c.getLong(3),
                    taken = taken, isVideo = video,
                    isScreenshot = Plan.isScreenshot(c.getString(2), path),
                )
            }
        }
        return byId.values.toList()
    }

    fun uri(ctx: Context, localId: String): Uri {
        val (kind, id) = localId.split(":", limit = 2)
        val base = if (kind == "video") MediaStore.Video.Media.EXTERNAL_CONTENT_URI else MediaStore.Images.Media.EXTERNAL_CONTENT_URI
        val uri = ContentUris.withAppendedId(base, id.toLong())
        // Keep the GPS position in the EXIF, which Android strips otherwise.
        if (Build.VERSION.SDK_INT >= 29 && kind == "image" &&
            ContextCompat.checkSelfPermission(ctx, Manifest.permission.ACCESS_MEDIA_LOCATION) == PackageManager.PERMISSION_GRANTED
        ) {
            return MediaStore.setRequireOriginal(uri)
        }
        return uri
    }

    fun meta(ctx: Context, localId: String): Meta {
        ctx.contentResolver.query(
            uri(ctx, localId).let { if (Build.VERSION.SDK_INT >= 29) MediaStore.getMediaUri(ctx, it) ?: it else it },
            arrayOf("_display_name", "mime_type", "_size"), null, null, null,
        )?.use { c ->
            if (c.moveToFirst()) return Meta(c.getString(0) ?: localId, c.getString(1), c.getLong(2))
        }
        throw ApiException(0, "asset not found")
    }

    fun sha256(ctx: Context, localId: String): String {
        val md = MessageDigest.getInstance("SHA-256")
        val buf = ByteArray(1024 * 1024)
        ctx.contentResolver.openInputStream(uri(ctx, localId))!!.use { input ->
            while (true) {
                val n = input.read(buf)
                if (n < 0) break
                md.update(buf, 0, n)
            }
        }
        return Plan.hex(md.digest())
    }

    /** The real size, read through: MediaStore's `_size` can lag behind an edit. */
    fun size(ctx: Context, localId: String): Long {
        ctx.contentResolver.openFileDescriptor(uri(ctx, localId), "r")?.use { fd ->
            if (fd.statSize >= 0) return fd.statSize
        }
        return meta(ctx, localId).size
    }

    /** Read [len] bytes at [offset]. */
    fun read(ctx: Context, localId: String, offset: Long, len: Int): ByteArray {
        ctx.contentResolver.openInputStream(uri(ctx, localId))!!.use { input ->
            var skip = offset
            while (skip > 0) {
                val n = input.skip(skip)
                if (n <= 0) break
                skip -= n
            }
            val out = ByteArray(len)
            var at = 0
            while (at < len) {
                val n = input.read(out, at, len - at)
                if (n < 0) break
                at += n
            }
            return if (at == len) out else out.copyOf(at)
        }
    }

    fun contentUris(ctx: Context, localIds: List<String>): List<Uri> =
        localIds.map { id ->
            val (kind, n) = id.split(":", limit = 2)
            val base = if (kind == "video") MediaStore.Video.Media.EXTERNAL_CONTENT_URI else MediaStore.Images.Media.EXTERNAL_CONTENT_URI
            ContentUris.withAppendedId(base, n.toLong())
        }
}
