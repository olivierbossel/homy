package ch.homy.calendar

import android.Manifest
import android.accounts.Account
import android.accounts.AccountManager
import android.app.Activity
import android.content.ContentResolver
import android.content.pm.PackageManager
import android.os.Bundle
import android.provider.CalendarContract
import android.provider.ContactsContract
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
    /** Sync the phone's calendars (default true, as before contacts). */
    var calendars: Boolean? = null
    /** Sync the phone's contacts. */
    var contacts: Boolean? = null
}

private val CALENDAR_PERMISSIONS = listOf(Manifest.permission.READ_CALENDAR, Manifest.permission.WRITE_CALENDAR)
private val CONTACTS_PERMISSIONS = listOf(Manifest.permission.READ_CONTACTS, Manifest.permission.WRITE_CONTACTS)

/**
 * Homy calendars and contacts on the phone, through one "Homy" account. Commands: `status`,
 * `connect`, `disconnect`, `sync`.
 */
@TauriPlugin(
    permissions = [
        Permission(strings = [Manifest.permission.READ_CALENDAR, Manifest.permission.WRITE_CALENDAR], alias = "calendar"),
        Permission(strings = [Manifest.permission.READ_CONTACTS, Manifest.permission.WRITE_CONTACTS], alias = "contacts"),
    ],
)
class HomyCalendarPlugin(private val activity: Activity) : Plugin(activity) {
    private class Pending(val config: SyncConfig, val calendars: Boolean, val contacts: Boolean)
    private var pending: Pending? = null

    private fun granted(list: List<String>) = list.all {
        ContextCompat.checkSelfPermission(activity, it) == PackageManager.PERMISSION_GRANTED
    }

    private fun granted(p: Pending) =
        (!p.calendars || granted(CALENDAR_PERMISSIONS)) && (!p.contacts || granted(CONTACTS_PERMISSIONS))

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
        val calendars = account != null && ContentResolver.getIsSyncable(account, CalendarContract.AUTHORITY) > 0
        val contacts = account != null && ContentResolver.getIsSyncable(account, ContactsContract.AUTHORITY) > 0
        ret.put("calendars", calendars)
        ret.put("contacts", contacts)
        val needed = (if (calendars) CALENDAR_PERMISSIONS else emptyList()) + (if (contacts) CONTACTS_PERMISSIONS else emptyList())
        ret.put("permission", if (granted(needed)) "granted" else "prompt")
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

    /** Add (or replace) the Homy account and choose what it syncs; asks for access first. */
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
        val p = Pending(SyncConfig(url, user, password), a.calendars ?: true, a.contacts ?: false)
        pending = p
        if (granted(p)) return finishConnect(invoke)
        val aliases = (if (p.calendars) listOf("calendar") else emptyList()) + (if (p.contacts) listOf("contacts") else emptyList())
        requestPermissionForAliases(aliases.toTypedArray(), invoke, "permissionDone")
    }

    @PermissionCallback
    private fun permissionDone(invoke: Invoke) {
        val p = pending
        if (p != null && granted(p)) finishConnect(invoke) else invoke.reject("permission", "permission")
    }

    private fun finishConnect(invoke: Invoke) {
        val p = pending ?: return invoke.reject("nothing to connect")
        val config = p.config
        pending = null
        val am = AccountManager.get(activity)
        // One Homy account per phone: a new sign-in replaces the old one.
        for (old in accounts()) if (old.name != config.username) am.removeAccountExplicitly(old)
        Store.save(activity, config)
        val account = Account(config.username, ACCOUNT_TYPE)
        if (accounts().none { it.name == account.name }) am.addAccountExplicitly(account, null, null)
        for ((authority, on) in listOf(CalendarContract.AUTHORITY to p.calendars, ContactsContract.AUTHORITY to p.contacts)) {
            ContentResolver.setIsSyncable(account, authority, if (on) 1 else 0)
            ContentResolver.setSyncAutomatically(account, authority, on)
            if (on) ContentResolver.addPeriodicSync(account, authority, Bundle.EMPTY, 3600)
            else ContentResolver.removePeriodicSync(account, authority, Bundle.EMPTY)
        }
        if (!p.contacts) {
            // Contacts this account brought to the phone go with it.
            val uri = ContactsContract.RawContacts.CONTENT_URI.buildUpon()
                .appendQueryParameter(ContactsContract.CALLER_IS_SYNCADAPTER, "true").build()
            runCatching {
                activity.contentResolver.delete(
                    uri, "${ContactsContract.RawContacts.ACCOUNT_NAME} = ? AND ${ContactsContract.RawContacts.ACCOUNT_TYPE} = ?",
                    arrayOf(account.name, account.type),
                )
            }
        }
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
        for (authority in listOf(CalendarContract.AUTHORITY, ContactsContract.AUTHORITY)) {
            if (ContentResolver.getIsSyncable(account, authority) > 0) ContentResolver.requestSync(account, authority, extras)
        }
    }

    /** Remove the account; Android deletes its calendars and contacts from the phone with it. */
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
