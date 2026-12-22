package ch.homy.photos

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.security.MessageDigest

class PlanTest {
    private fun asset(id: String, folders: List<String>, edited: Boolean = false, live: Boolean = false,
                      video: Boolean = false, screenshot: Boolean = false) =
        AssetInfo(id, folders, 100, isVideo = video, isLive = live, isScreenshot = screenshot, isEdited = edited)

    @Test
    fun versionsFollowTheEditedSetting() {
        val a = asset("a", listOf(), edited = true, live = true)
        assertEquals(listOf("edited", "motion"), Plan.versions(a, EditedVersions.EDITED))
        assertEquals(listOf("original", "edited", "motion"), Plan.versions(a, EditedVersions.BOTH))
        assertEquals(listOf("original"), Plan.versions(asset("b", listOf()), EditedVersions.BOTH))
    }

    @Test
    fun workTakesEachAssetOnceInFolderOrder() {
        val folders = listOf(
            FolderRule("trips", "Trips", true),
            FolderRule("camera", "Camera", true),
            FolderRule("off", "WhatsApp", false),
        )
        val assets = listOf(
            asset("1", listOf("camera", "trips")), asset("2", listOf("camera")), asset("3", listOf("off")),
            asset("4", listOf("camera"), screenshot = true), asset("5", listOf("camera"), video = true),
        )
        val work = Plan.work(assets, folders, BackupSettings(), emptyMap())
        assertEquals(listOf("1", "2", "4", "5"), work.map { it.asset.localId })
        assertEquals("trips", work[0].folderId)
        assertEquals("screenshot", work[2].sort)
        val noVideos = Plan.work(assets, folders, BackupSettings(videos = false), emptyMap())
        assertEquals(listOf("1", "2", "4"), noVideos.map { it.asset.localId })
    }

    @Test
    fun doneAndUnchangedIsSkipped() {
        val folders = listOf(FolderRule("c", "Camera", true))
        val a = asset("1", listOf("c"))
        val done = mapOf(Plan.key("1", "original") to CacheEntry(100, "x", done = true))
        assertTrue(Plan.work(listOf(a), folders, BackupSettings(), done).isEmpty())
        val changed = mapOf(Plan.key("1", "original") to CacheEntry(50, "x", done = true))
        assertEquals(1, Plan.work(listOf(a), folders, BackupSettings(), changed).size)
    }

    @Test
    fun chunksCoverTheFileFromAnOffset() {
        val c = Plan.chunks(20, 4, 8)
        assertEquals(listOf(4L, 12L), c.map { it.first })
        assertEquals(listOf(8, 8), c.map { it.second })
        assertEquals(5, Plan.chunks(21, 0, 8).last().second)
        assertTrue(Plan.chunks(8, 8, 8).isEmpty())
    }

    @Test
    fun statusesAndScreenshots() {
        assertTrue(Plan.isDone("duplicate"))
        assertFalse(Plan.isDone("new"))
        assertTrue(Plan.isScreenshot("Screenshots", null))
        assertTrue(Plan.isScreenshot("x", "Pictures/Screenshots/"))
        assertFalse(Plan.isScreenshot("Camera", "DCIM/Camera/"))
    }

    @Test
    fun hexOfASha256() {
        val d = MessageDigest.getInstance("SHA-256").digest("abc".toByteArray())
        assertEquals("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad", Plan.hex(d))
    }
}
