package ch.homy.photos

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import android.os.Build
import android.provider.MediaStore
import android.provider.Settings
import androidx.activity.result.ActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.core.content.ContextCompat
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class ConfigureArgs {
    var serverUrl: String? = null
    var token: String? = null
    var deviceId: String? = null
    var wifiOnly: Boolean? = null
    var chargingOnly: Boolean? = null
}

@InvokeArg
class SyncArgs {
    var force: Boolean? = null
}

@InvokeArg
class FreeArgs {
    var localIds: List<String> = emptyList()
}

/** Phone backup on Android. Commands: `info`, `status`, `permission`, `folders`, `configure`, `sync`, `free`. */
@TauriPlugin(
    permissions = [
        Permission(strings = [Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VIDEO], alias = "media"),
        Permission(strings = [Manifest.permission.READ_EXTERNAL_STORAGE], alias = "mediaLegacy"),
        Permission(strings = [Manifest.permission.ACCESS_MEDIA_LOCATION], alias = "location"),
    ],
)
class HomyPhotosPlugin(private val activity: Activity) : Plugin(activity) {
    private var freeing: List<String> = emptyList()

    private fun granted(p: String) =
        ContextCompat.checkSelfPermission(activity, p) == PackageManager.PERMISSION_GRANTED

    private fun permissionState(): String = when {
        Build.VERSION.SDK_INT >= 33 && granted(Manifest.permission.READ_MEDIA_IMAGES) -> "granted"
        Build.VERSION.SDK_INT >= 34 && granted("android.permission.READ_MEDIA_VISUAL_USER_SELECTED") -> "limited"
        Build.VERSION.SDK_INT < 33 && granted(Manifest.permission.READ_EXTERNAL_STORAGE) -> "granted"
        else -> "prompt"
    }

    @Command
    fun info(invoke: Invoke) {
        val name = Settings.Global.getString(activity.contentResolver, Settings.Global.DEVICE_NAME)
            ?: "${Build.MANUFACTURER} ${Build.MODEL}"
        val version = runCatching {
            activity.packageManager.getPackageInfo(activity.packageName, 0).versionName
        }.getOrNull() ?: ""
        val ret = JSObject()
        ret.put("name", name)
        ret.put("model", Build.MODEL)
        ret.put("platform", "android")
        ret.put("appVersion", version)
        invoke.resolve(ret)
    }

    @Command
    fun status(invoke: Invoke) {
        val s = Engine.status
        val backup = JSObject()
        backup.put("running", s.running)
        backup.put("phase", s.phase)
        backup.put("total", s.total)
        backup.put("done", s.done)
        backup.put("failed", s.failed)
        backup.put("lastRun", s.lastRun)
        backup.put("lastError", s.lastError)
        val ret = JSObject()
        ret.put("permission", permissionState())
        val config = Store.loadConfig(activity)
        ret.put("configured", config != null)
        ret.put("deviceId", config?.deviceId ?: Store.lastDeviceId(activity))
        ret.put("backup", backup)
        invoke.resolve(ret)
    }

    @Command
    fun permission(invoke: Invoke) {
        val aliases = when {
            Build.VERSION.SDK_INT >= 33 -> arrayOf("media", "location")
            Build.VERSION.SDK_INT >= 29 -> arrayOf("mediaLegacy", "location")
            else -> arrayOf("mediaLegacy")
        }
        requestPermissionForAliases(aliases, invoke, "permissionDone")
    }

    @PermissionCallback
    private fun permissionDone(invoke: Invoke) {
        val ret = JSObject()
        ret.put("permission", permissionState())
        invoke.resolve(ret)
    }

    @Command
    fun folders(invoke: Invoke) {
        Thread {
            val list = JSArray()
            for (f in Library.folders(activity)) {
                val o = JSObject()
                o.put("id", f.id)
                o.put("name", f.name)
                o.put("count", f.count)
                o.put("kind", f.kind)
                list.put(o)
            }
            val ret = JSObject()
            ret.put("folders", list)
            invoke.resolve(ret)
        }.start()
    }

    /** Where to back up to, or stop (all fields empty): the session token, server and device. */
    @Command
    fun configure(invoke: Invoke) {
        val a = invoke.parseArgs(ConfigureArgs::class.java)
        val url = a.serverUrl
        val token = a.token
        val device = a.deviceId
        if (url != null && token != null && device != null) {
            val last = Store.loadConfig(activity)?.deviceId ?: Store.lastDeviceId(activity)
            if (last != device) Store.clearCache(activity)
            Store.setLastDeviceId(activity, device)
            Store.saveConfig(activity, BackupConfig(url, token, device, a.wifiOnly ?: true, a.chargingOnly ?: false))
        } else {
            // Off: the phone keeps which device it is (and what it sent), to pick up again later.
            Engine.cancel()
            Store.saveConfig(activity, null)
        }
        Scheduler.schedule(activity)
        invoke.resolve()
    }

    @Command
    fun sync(invoke: Invoke) {
        val a = invoke.parseArgs(SyncArgs::class.java)
        val ret = JSObject()
        ret.put("started", Engine.start(activity, a.force ?: true))
        invoke.resolve(ret)
    }

    /** Delete photos from the phone; Android asks the member to confirm (Android 11 and later). */
    @Command
    fun free(invoke: Invoke) {
        val a = invoke.parseArgs(FreeArgs::class.java)
        if (Build.VERSION.SDK_INT < 30 || a.localIds.isEmpty()) {
            val ret = JSObject()
            ret.put("deleted", JSArray())
            invoke.resolve(ret)
            return
        }
        freeing = a.localIds
        val pending = MediaStore.createDeleteRequest(activity.contentResolver, Library.contentUris(activity, a.localIds))
        startIntentSenderForResult(invoke, IntentSenderRequest.Builder(pending.intentSender).build(), "freed")
    }

    @ActivityCallback
    private fun freed(invoke: Invoke, result: ActivityResult) {
        val list = JSArray()
        if (result.resultCode == Activity.RESULT_OK) freeing.forEach { list.put(it) }
        freeing = emptyList()
        val ret = JSObject()
        ret.put("deleted", list)
        invoke.resolve(ret)
    }
}
