package ch.homy.photos

/** How a phone sends edited photos (the device setting `edited`). */
enum class EditedVersions { ORIGINAL, EDITED, BOTH;
    companion object {
        fun of(s: String?) = when (s) {
            "original" -> ORIGINAL
            "both" -> BOTH
            else -> EDITED
        }
    }
}

/** The device's backup settings, as Homy stores them. */
data class BackupSettings(
    val wifiOnly: Boolean = true,
    val chargingOnly: Boolean = false,
    val edited: EditedVersions = EditedVersions.EDITED,
    val smartSort: Boolean = true,
    val videos: Boolean = true,
)

/** A phone folder's rule, as Homy stores it. */
data class FolderRule(val folderId: String, val name: String, val enabled: Boolean)

/** What the sync needs to know of a photo or video in the library. */
data class AssetInfo(
    val localId: String,
    val folderIds: List<String>,
    /** Last change, in seconds. */
    val modified: Long,
    /** When it was taken, in milliseconds. */
    val taken: Long? = null,
    val isVideo: Boolean = false,
    val isLive: Boolean = false,
    val isScreenshot: Boolean = false,
    val isEdited: Boolean = false,
)

/** One file to back up: a version (`original`, `edited` or `motion`) of an asset. */
data class WorkItem(
    val asset: AssetInfo,
    val version: String,
    /** The enabled folder whose rule applies. */
    val folderId: String,
    /** `photo` or `screenshot`, for smart sorting. */
    val sort: String,
) {
    val key get() = Plan.key(asset.localId, version)
}

/** What the phone remembers of a version it handled. */
data class CacheEntry(
    val modified: Long,
    val sha256: String? = null,
    /** Homy has it (or it was deleted there): nothing more to do until it changes. */
    val done: Boolean = false,
    /** An upload in progress, to resume. */
    val upload: String? = null,
)

/** What Phone backup decides, apart from MediaStore and the network. */
object Plan {
    const val CHUNK_SIZE = 8 * 1024 * 1024
    const val BATCH_SIZE = 200

    fun key(localId: String, version: String) = "$localId|$version"

    /** The versions of an asset to send. A Live Photo's video goes after its still. */
    fun versions(a: AssetInfo, edited: EditedVersions): List<String> {
        val out = when {
            a.isEdited && edited == EditedVersions.EDITED -> mutableListOf("edited")
            a.isEdited && edited == EditedVersions.BOTH -> mutableListOf("original", "edited")
            else -> mutableListOf("original")
        }
        if (a.isLive && !a.isVideo) out.add("motion")
        return out
    }

    /**
     * The work to do, in the order of the enabled folders, each asset once (in the first enabled
     * folder that holds it), skipping versions already done and unchanged since.
     */
    fun work(
        assets: List<AssetInfo>,
        folders: List<FolderRule>,
        settings: BackupSettings,
        cache: Map<String, CacheEntry>,
    ): List<WorkItem> {
        val seen = HashSet<String>()
        val out = ArrayList<WorkItem>()
        for (folder in folders.filter { it.enabled }.map { it.folderId }) {
            for (a in assets) {
                if (!a.folderIds.contains(folder) || !seen.add(a.localId)) continue
                if (a.isVideo && !settings.videos) continue
                for (v in versions(a, settings.edited)) {
                    val item = WorkItem(a, v, folder, if (a.isScreenshot) "screenshot" else "photo")
                    val c = cache[item.key]
                    if (c != null && c.done && c.modified == a.modified) continue
                    out.add(item)
                }
            }
        }
        return out
    }

    /** The chunks of a file of [size] bytes from [offset]: start and length. */
    fun chunks(size: Long, offset: Long = 0, chunk: Int = CHUNK_SIZE): List<Pair<Long, Int>> {
        val out = ArrayList<Pair<Long, Int>>()
        var at = offset
        while (at < size) {
            val len = minOf(chunk.toLong(), size - at).toInt()
            out.add(at to len)
            at += len
        }
        return out
    }

    /** Whether the check's answer means there is nothing to send. */
    fun isDone(status: String) = status == "backed_up" || status == "duplicate" || status == "deleted"

    /** Whether a MediaStore bucket or path holds screenshots. */
    fun isScreenshot(bucket: String?, relativePath: String?): Boolean {
        val b = bucket.orEmpty()
        val p = relativePath.orEmpty()
        return b.equals("Screenshots", ignoreCase = true) || p.contains("/Screenshots", ignoreCase = true) ||
            p.startsWith("Screenshots", ignoreCase = true)
    }

    fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02x".format(it) }
}
