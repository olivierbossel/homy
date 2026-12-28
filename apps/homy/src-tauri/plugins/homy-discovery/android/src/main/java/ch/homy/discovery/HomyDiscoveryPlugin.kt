package ch.homy.discovery

import android.app.Activity
import android.content.Context
import android.content.pm.PackageManager
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.os.Build
import android.os.Handler
import android.os.Looper
import androidx.core.content.ContextCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.net.HttpURLConnection
import java.net.Inet4Address
import java.net.InetAddress
import java.net.URL
import java.security.cert.CertificateException
import javax.net.ssl.SSLException
import kotlin.concurrent.thread
import org.json.JSONException

private const val SERVICE = "_homy._tcp"
private const val LOOK_MS = 2000L
private const val ANSWER_MS = 6000
private const val NETWORK = "android.permission.ACCESS_LOCAL_NETWORK"

@InvokeArg
class ProbeArgs {
    lateinit var url: String
}

@InvokeArg
class NetworkArgs {
    var url: String? = null
    var ask: Boolean = true
}

/**
 * Finds the Homy servers of the home network and checks that one answers.
 * Commands: `network`, `find`, `probe`.
 */
@TauriPlugin(permissions = [Permission(strings = [NETWORK], alias = "network")])
class HomyDiscoveryPlugin(private val activity: Activity) : Plugin(activity) {
    private val main = Handler(Looper.getMainLooper())

    /** Everything here runs on the main thread, where NsdManager calls back. */
    private inner class Look(private val invoke: Invoke) : NsdManager.DiscoveryListener {
        private val nsd = activity.getSystemService(Context.NSD_SERVICE) as NsdManager
        private val waiting = ArrayDeque<NsdServiceInfo>()
        private val found = linkedMapOf<String, JSObject>()
        private var resolving = false
        private var done = false

        fun start() {
            nsd.discoverServices(SERVICE, NsdManager.PROTOCOL_DNS_SD, this)
            main.postDelayed({ finish() }, LOOK_MS)
        }

        private fun finish() {
            if (done) return
            done = true
            runCatching { nsd.stopServiceDiscovery(this) }
            val servers = JSArray()
            found.values.sortedBy { it.getString("name") }.forEach { servers.put(it) }
            invoke.resolve(JSObject().apply { put("servers", servers) })
        }

        /** Older Androids resolve one service at a time, and refuse a second. */
        @Suppress("DEPRECATION")
        private fun next() {
            if (done || resolving) return
            val service = waiting.removeFirstOrNull() ?: return
            resolving = true
            nsd.resolveService(service, object : NsdManager.ResolveListener {
                override fun onServiceResolved(info: NsdServiceInfo) {
                    main.post {
                        read(info)?.let { found[it.getString("id")] = it }
                        resolving = false
                        next()
                    }
                }

                override fun onResolveFailed(info: NsdServiceInfo, code: Int) {
                    main.post {
                        resolving = false
                        next()
                    }
                }
            })
        }

        override fun onServiceFound(info: NsdServiceInfo) {
            main.post {
                waiting.add(info)
                next()
            }
        }

        override fun onStartDiscoveryFailed(type: String, code: Int) {
            main.post { finish() }
        }

        override fun onServiceLost(info: NsdServiceInfo) {}
        override fun onDiscoveryStarted(type: String) {}
        override fun onDiscoveryStopped(type: String) {}
        override fun onStopDiscoveryFailed(type: String, code: Int) {}
    }

    @Suppress("DEPRECATION")
    private fun read(info: NsdServiceInfo): JSObject? {
        fun text(key: String) = info.attributes[key]?.let { String(it, Charsets.UTF_8) }
        val id = text("id") ?: return null
        val name = text("name") ?: return null
        val host = info.host ?: return null
        // Not every Android opens .local names: the address first.
        val urls = JSArray()
        if (host is Inet4Address) urls.put("http://${host.hostAddress}:${info.port}")
        urls.put("http://homy-${id.take(12)}.local:${info.port}")
        return JSObject().apply {
            put("id", id)
            put("name", name)
            put("version", text("version") ?: "")
            put("urls", urls)
        }
    }

    /**
     * Whether the app may reach `url` (without one: the home network). Since Android 17 the member
     * decides, for the page as well as for this plugin; `ask` lets the system put the question.
     */
    @Command
    fun network(invoke: Invoke) {
        val args = invoke.parseArgs(NetworkArgs::class.java)
        thread {
            val allowed = mayUseNetwork() || args.url?.let { !isHome(it) } == true
            if (allowed || !args.ask) answerNetwork(invoke, allowed, false)
            else main.post { requestPermissionForAlias("network", invoke, "networkDone") }
        }
    }

    @PermissionCallback
    private fun networkDone(invoke: Invoke) = answerNetwork(invoke, mayUseNetwork(), true)

    private fun answerNetwork(invoke: Invoke, allowed: Boolean, asked: Boolean) =
        invoke.resolve(JSObject().apply {
            put("allowed", allowed)
            put("asked", asked)
        })

    private fun mayUseNetwork() = Build.VERSION.SDK_INT < 37 ||
        ContextCompat.checkSelfPermission(activity, NETWORK) == PackageManager.PERMISSION_GRANTED

    /** By where the name leads: a public name can lead to a server at home. */
    private fun isHome(url: String): Boolean {
        val host = runCatching { URL(url).host }.getOrNull() ?: return false
        if (host.trimEnd('.').endsWith(".local", ignoreCase = true)) return true
        return runCatching { InetAddress.getAllByName(host.trim('[', ']')) }
            .getOrDefault(emptyArray())
            .any { isHome(it) }
    }

    private fun isHome(address: InetAddress): Boolean {
        val b = address.address.map { it.toInt() and 0xff }
        val shared = b.size == 4 && b[0] == 100 && b[1] in 64..127
        val unique = b.size == 16 && b[0] and 0xfe == 0xfc
        return address.isSiteLocalAddress || address.isLinkLocalAddress || shared || unique
    }

    @Command
    fun find(invoke: Invoke) {
        main.post { Look(invoke).start() }
    }

    @Command
    fun probe(invoke: Invoke) {
        val url = invoke.parseArgs(ProbeArgs::class.java).url
        thread { invoke.resolve(ask(url)) }
    }

    private fun ask(url: String): JSObject {
        val answer = JSObject()
        try {
            val http = URL("$url/api/health").openConnection() as HttpURLConnection
            http.connectTimeout = ANSWER_MS
            http.readTimeout = ANSWER_MS
            try {
                val status = http.responseCode
                val stream = if (status < 400) http.inputStream else http.errorStream
                val text = stream?.bufferedReader()?.use { it.readText() } ?: ""
                answer.put("kind", "answer")
                answer.put("status", status)
                try {
                    answer.put("body", JSObject(text))
                } catch (_: JSONException) {
                    // Not Homy: the app says so.
                }
            } finally {
                http.disconnect()
            }
        } catch (e: Exception) {
            val refused = generateSequence<Throwable>(e) { it.cause }.any { it is CertificateException }
            answer.put("kind", if (refused || e is SSLException) "certificate" else "unreachable")
        }
        return answer
    }
}
