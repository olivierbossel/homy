package ch.homy.calendar

import okhttp3.Credentials
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.IOException
import java.util.concurrent.TimeUnit

class AuthException : IOException("the app password was refused")
/** The server forgot the sync token: sync everything again. */
class TokenGoneException : IOException("sync token no longer valid")
/** If-Match / If-None-Match failed: someone else changed the object. */
class PreconditionException : IOException("changed on the server")
/** The calendar or object can't be written by this member. */
class ForbiddenException : IOException("not allowed")

/** CalDAV and CardDAV over HTTP, signed in with the member's email and app password. */
class DavClient(config: SyncConfig) {
    private val base: HttpUrl = config.serverUrl.trimEnd('/').plus("/").toHttpUrl()
    private val auth = Credentials.basic(config.username, config.password, Charsets.UTF_8)
    private val http = OkHttpClient.Builder()
        .connectTimeout(20, TimeUnit.SECONDS)
        .readTimeout(60, TimeUnit.SECONDS)
        .followRedirects(false)
        .build()
    private val xml = "application/xml; charset=utf-8".toMediaType()
    private val ics = "text/calendar; charset=utf-8".toMediaType()
    private val vcf = "text/vcard; charset=utf-8".toMediaType()

    /** An href (absolute path or URL) on this server. */
    fun url(href: String): HttpUrl = base.resolve(href) ?: throw IOException("bad href $href")

    private class Answer(val code: Int, val body: String, val etag: String?)

    private fun call(req: Request.Builder): Answer {
        http.newCall(req.header("Authorization", auth).build()).execute().use { r ->
            val body = r.body?.string() ?: ""
            if (r.code == 401) throw AuthException()
            return Answer(r.code, body, r.header("ETag"))
        }
    }

    private fun expect(a: Answer, vararg ok: Int): Answer {
        if (a.code in ok) return a
        throw when (a.code) {
            412 -> PreconditionException()
            403 -> ForbiddenException()
            else -> IOException("HTTP ${a.code}")
        }
    }

    /** The member's calendars: the collections in the calendar home. */
    fun calendars(): List<RemoteCalendar> {
        val a = call(
            Request.Builder().url(url("dav/calendars/")).header("Depth", "1")
                .method("PROPFIND", Dav.PROPFIND_CALENDARS.toRequestBody(xml)),
        )
        return Dav.parseCalendars(expect(a, 207).body)
    }

    /** The member's address books: the collections in the address book home. */
    fun addressBooks(): List<RemoteBook> {
        val a = call(
            Request.Builder().url(url("dav/addressbooks/")).header("Depth", "1")
                .method("PROPFIND", Dav.PROPFIND_BOOKS.toRequestBody(xml)),
        )
        return Dav.parseBooks(expect(a, 207).body)
    }

    fun fetchCards(book: String, hrefs: List<String>): List<Fetched> =
        hrefs.chunked(50).flatMap { chunk ->
            val a = call(
                Request.Builder().url(url(book)).header("Depth", "1")
                    .method("REPORT", Dav.cardMultiget(chunk).toRequestBody(xml)),
            )
            Dav.parseMultiget(expect(a, 207).body)
        }

    /** Write a card; a new one only if nothing is there, else only over `etag`. New ETag. */
    fun putCard(href: String, body: String, etag: String?): String? {
        val req = Request.Builder().url(url(href)).put(body.toRequestBody(vcf))
        if (etag == null) req.header("If-None-Match", "*") else req.header("If-Match", etag)
        return expect(call(req), 200, 201, 204).etag
    }

    /** Objects changed and removed since `token` (all objects when it is null). */
    fun changes(calendar: String, token: String?): Changes {
        val a = call(
            Request.Builder().url(url(calendar)).header("Depth", "1")
                .method("REPORT", Dav.syncCollection(token).toRequestBody(xml)),
        )
        if (token != null && (a.code == 403 || a.code == 409) && a.body.contains("valid-sync-token")) {
            throw TokenGoneException()
        }
        return Dav.parseChanges(expect(a, 207).body)
    }

    fun fetch(calendar: String, hrefs: List<String>): List<Fetched> =
        hrefs.chunked(50).flatMap { chunk ->
            val a = call(
                Request.Builder().url(url(calendar)).header("Depth", "1")
                    .method("REPORT", Dav.multiget(chunk).toRequestBody(xml)),
            )
            Dav.parseMultiget(expect(a, 207).body)
        }

    /** Write an object; a new one only if nothing is there, else only over `etag`. New ETag. */
    fun put(href: String, body: String, etag: String?): String? {
        val req = Request.Builder().url(url(href)).put(body.toRequestBody(ics))
        if (etag == null) req.header("If-None-Match", "*") else req.header("If-Match", etag)
        return expect(call(req), 200, 201, 204).etag
    }

    fun delete(href: String, etag: String?) {
        val req = Request.Builder().url(url(href)).delete()
        if (etag != null) req.header("If-Match", etag)
        expect(call(req), 200, 204, 404, 410)
    }
}
