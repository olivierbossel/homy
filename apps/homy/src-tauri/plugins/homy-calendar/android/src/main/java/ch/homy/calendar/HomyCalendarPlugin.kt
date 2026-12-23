package ch.homy.calendar

import android.Manifest
import android.accounts.Account
import android.accounts.AccountManager
import android.app.Activity
import android.content.ContentResolver
import android.content.pm.PackageManager
import android.os.Bundle
import android.provider.CalendarContract
import androidx.core.content.ContextCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class ConnectArgs {
    var serverUrl: String? = null
    var username: String? = null
    var password: String? = null
}

/** Homy calendars in the phone's calendar. Commands: `status`, `connect`, `disconnect`, `sync`. */
@TauriPlugin(
    permissions = [
        Permission(strings = [Manifest.permission.READ_CALENDAR, Manifest.permission.WRITE_CALENDAR], alias = "calendar"),
    ],
)
class HomyCalendarPlugin(private val activity: Activity) : Plugin(activity) {
    private var pending: SyncConfig? = null

    private fun granted() = listOf(Manifest.permission.READ_CALENDAR, Manifest.permission.WRITE_CALENDAR).all {
        ContextCompat.checkSelfPermission(activity, it) == PackageManager.PERMISSION_GRANTED
    }

    private fun accounts(): Array<Account> = AccountManager.get(activity).getAccountsByType(ACCOUNT_TYPE)

    private fun iso(ms: Long): String =
        java.text.SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss'Z'", java.util.Locale.US)
            .apply { timeZone = java.util.TimeZone.getTimeZone("UTC") }.format(ms)

    @Command
    fun status(invoke: Invoke) {
        val config = Store.load(activity)
        val account = accounts().firstOrNull()
        val ret = JSObject()
        ret.put("connected", config != null && account != null)
        ret.put("account", account?.name)
        ret.put("permission", if (granted()) "granted" else "prompt")
        val last = Store.lastSync(activity)
        ret.put("lastSync", if (last > 0) iso(last) else null)
        ret.put("lastError", Store.lastError(activity))
        ret.put(
            "device",
            android.provider.Settings.Global.getString(activity.contentResolver, android.provider.Settings.Global.DEVICE_NAME)
                ?: "${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL}",
        )
        invoke.resolve(ret)
    }

    /** Add (or replace) the Homy account; asks for calendar access first. */
    @Command
    fun connect(invoke: Invoke) {
        val a = invoke.parseArgs(ConnectArgs::class.java)
        val url = a.serverUrl
        val user = a.username
        val password = a.password
        if (url.isNullOrBlank() || user.isNullOrBlank() || password.isNullOrBlank()) {
            invoke.reject("serverUrl, username and password are required")
            return
        }
        pending = SyncConfig(url, user, password)
        if (granted()) finishConnect(invoke)
        else requestPermissionForAlias("calendar", invoke, "permissionDone")
    }

    @PermissionCallback
    private fun permissionDone(invoke: Invoke) {
        if (granted()) finishConnect(invoke) else invoke.reject("permission", "permission")
    }

    private fun finishConnect(invoke: Invoke) {
        val config = pending ?: return invoke.reject("nothing to connect")
        pending = null
        val am = AccountManager.get(activity)
        // One Homy account per phone: a new sign-in replaces the old one.
        for (old in accounts()) if (old.name != config.username) am.removeAccountExplicitly(old)
        Store.save(activity, config)
        val account = Account(config.username, ACCOUNT_TYPE)
        if (accounts().none { it.name == account.name }) am.addAccountExplicitly(account, null, null)
        val authority = CalendarContract.AUTHORITY
        ContentResolver.setIsSyncable(account, authority, 1)
        ContentResolver.setSyncAutomatically(account, authority, true)
        ContentResolver.addPeriodicSync(account, authority, Bundle.EMPTY, 3600)
        requestSync(account)
        val ret = JSObject()
        ret.put("connected", true)
        invoke.resolve(ret)
    }

    private fun requestSync(account: Account) {
        val extras = Bundle().apply {
            putBoolean(ContentResolver.SYNC_EXTRAS_MANUAL, true)
            putBoolean(ContentResolver.SYNC_EXTRAS_EXPEDITED, true)
        }
        ContentResolver.requestSync(account, CalendarContract.AUTHORITY, extras)
    }

    /** Remove the account; Android deletes its calendars from the phone with it. */
    @Command
    fun disconnect(invoke: Invoke) {
        val am = AccountManager.get(activity)
        for (a in accounts()) am.removeAccountExplicitly(a)
        Store.save(activity, null)
        invoke.resolve()
    }

    @Command
    fun sync(invoke: Invoke) {
        val account = accounts().firstOrNull()
        if (account != null) requestSync(account)
        val ret = JSObject()
        ret.put("started", account != null)
        invoke.resolve(ret)
    }
}
