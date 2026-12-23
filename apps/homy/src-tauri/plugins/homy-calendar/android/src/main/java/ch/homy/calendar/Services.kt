package ch.homy.calendar

import android.accounts.AbstractAccountAuthenticator
import android.accounts.Account
import android.accounts.AccountAuthenticatorResponse
import android.accounts.AccountManager
import android.app.Service
import android.content.AbstractThreadedSyncAdapter
import android.content.ContentProviderClient
import android.content.Context
import android.content.Intent
import android.content.SyncResult
import android.os.Bundle
import android.os.IBinder
import android.util.Log
import java.io.IOException

const val ACCOUNT_TYPE = "ch.homy"

/** The "Homy" account type. Accounts are only added from the app, so every request says so. */
class Authenticator(private val context: Context) : AbstractAccountAuthenticator(context) {
    private fun openApp(): Bundle {
        val launch = context.packageManager.getLaunchIntentForPackage(context.packageName)
        return Bundle().apply {
            if (launch != null) putParcelable(AccountManager.KEY_INTENT, launch)
            else {
                putInt(AccountManager.KEY_ERROR_CODE, AccountManager.ERROR_CODE_UNSUPPORTED_OPERATION)
                putString(AccountManager.KEY_ERROR_MESSAGE, "Add Homy calendars from the Homy app")
            }
        }
    }

    override fun editProperties(r: AccountAuthenticatorResponse?, accountType: String?): Bundle =
        throw UnsupportedOperationException()

    override fun addAccount(
        r: AccountAuthenticatorResponse?, accountType: String?, authTokenType: String?,
        requiredFeatures: Array<out String>?, options: Bundle?,
    ): Bundle = openApp()

    override fun confirmCredentials(r: AccountAuthenticatorResponse?, account: Account?, options: Bundle?): Bundle? = null

    override fun getAuthToken(
        r: AccountAuthenticatorResponse?, account: Account?, authTokenType: String?, options: Bundle?,
    ): Bundle = openApp()

    override fun getAuthTokenLabel(authTokenType: String?): String? = null

    override fun updateCredentials(
        r: AccountAuthenticatorResponse?, account: Account?, authTokenType: String?, options: Bundle?,
    ): Bundle = openApp()

    override fun hasFeatures(r: AccountAuthenticatorResponse?, account: Account?, features: Array<out String>?): Bundle =
        Bundle().apply { putBoolean(AccountManager.KEY_BOOLEAN_RESULT, false) }
}

class AuthenticatorService : Service() {
    private lateinit var authenticator: Authenticator
    override fun onCreate() {
        authenticator = Authenticator(this)
    }
    override fun onBind(intent: Intent?): IBinder? = authenticator.iBinder
}

/** Android calls it periodically, after local edits, and when the app asks. */
class SyncAdapter(context: Context) : AbstractThreadedSyncAdapter(context, true, false) {
    override fun onPerformSync(
        account: Account, extras: Bundle, authority: String, provider: ContentProviderClient, result: SyncResult,
    ) {
        val config = Store.load(context)
        if (config == null || config.username != account.name) {
            result.stats.numAuthExceptions++
            return
        }
        try {
            CalendarSync(account, provider, DavClient(config), result).run()
            Store.recordSync(context, null)
        } catch (e: AuthException) {
            result.stats.numAuthExceptions++
            Store.recordSync(context, "auth")
        } catch (e: IOException) {
            Log.w(CalendarSync.TAG, "sync failed", e)
            result.stats.numIoExceptions++
            Store.recordSync(context, e.message ?: "network")
        } catch (e: RuntimeException) {
            Log.e(CalendarSync.TAG, "sync failed", e)
            result.databaseError = true
            Store.recordSync(context, e.message ?: "error")
        }
    }
}

class SyncService : Service() {
    override fun onCreate() {
        synchronized(lock) { if (adapter == null) adapter = SyncAdapter(applicationContext) }
    }
    override fun onBind(intent: Intent?): IBinder? = adapter!!.syncAdapterBinder

    companion object {
        private val lock = Any()
        private var adapter: SyncAdapter? = null
    }
}

/** The same account's contacts: Android calls it like the calendar adapter. */
class ContactsSyncAdapter(context: Context) : AbstractThreadedSyncAdapter(context, true, false) {
    override fun onPerformSync(
        account: Account, extras: Bundle, authority: String, provider: ContentProviderClient, result: SyncResult,
    ) {
        val config = Store.load(context)
        if (config == null || config.username != account.name) {
            result.stats.numAuthExceptions++
            return
        }
        try {
            ContactsSync(account, provider, DavClient(config), result).run()
            Store.recordSync(context, null)
        } catch (e: AuthException) {
            result.stats.numAuthExceptions++
            Store.recordSync(context, "auth")
        } catch (e: IOException) {
            Log.w(ContactsSync.TAG, "sync failed", e)
            result.stats.numIoExceptions++
            Store.recordSync(context, e.message ?: "network")
        } catch (e: RuntimeException) {
            Log.e(ContactsSync.TAG, "sync failed", e)
            result.databaseError = true
            Store.recordSync(context, e.message ?: "error")
        }
    }
}

class ContactsSyncService : Service() {
    override fun onCreate() {
        synchronized(lock) { if (adapter == null) adapter = ContactsSyncAdapter(applicationContext) }
    }
    override fun onBind(intent: Intent?): IBinder? = adapter!!.syncAdapterBinder

    companion object {
        private val lock = Any()
        private var adapter: ContactsSyncAdapter? = null
    }
}
