package ch.homy.calendar

import org.w3c.dom.Element
import org.w3c.dom.Node
import java.io.StringReader
import javax.xml.parsers.DocumentBuilderFactory
import org.xml.sax.InputSource

/** A calendar collection on the server. */
data class RemoteCalendar(
    val href: String,
    val name: String,
    /** ARGB, or null when the server gives none. */
    val color: Int?,
    val writable: Boolean,
)

/** An address book on the server. */
data class RemoteBook(val href: String, val name: String, val writable: Boolean)

/** An object's href and ETag. */
data class Etagged(val href: String, val etag: String?)

/** What changed since a sync token. */
data class Changes(val changed: List<Etagged>, val deleted: List<String>, val token: String?)

/** An object's href, ETag and iCalendar text. */
data class Fetched(val href: String, val etag: String?, val data: String)

/** CalDAV and CardDAV request bodies and multistatus parsing; no network, so it is unit tested. */
object Dav {
    const val DAV = "DAV:"
    const val CALDAV = "urn:ietf:params:xml:ns:caldav"
    const val CARDDAV = "urn:ietf:params:xml:ns:carddav"

    const val PROPFIND_BOOKS = """<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:">
  <d:prop><d:resourcetype/><d:displayname/><d:current-user-privilege-set/></d:prop>
</d:propfind>"""

    fun cardMultiget(hrefs: List<String>): String = buildString {
        append("""<?xml version="1.0" encoding="utf-8"?>""")
        append("""<card:addressbook-multiget xmlns:d="DAV:" xmlns:card="urn:ietf:params:xml:ns:carddav">""")
        append("<d:prop><d:getetag/><card:address-data/></d:prop>")
        for (h in hrefs) append("<d:href>").append(esc(h)).append("</d:href>")
        append("</card:addressbook-multiget>")
    }
    const val APPLE = "http://apple.com/ns/ical/"

    const val PROPFIND_CALENDARS = """<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:ic="http://apple.com/ns/ical/">
  <d:prop><d:resourcetype/><d:displayname/><ic:calendar-color/><d:current-user-privilege-set/></d:prop>
</d:propfind>"""

    fun syncCollection(token: String?): String = """<?xml version="1.0" encoding="utf-8"?>
<d:sync-collection xmlns:d="DAV:">
  <d:sync-token>${esc(token ?: "")}</d:sync-token>
  <d:sync-level>1</d:sync-level>
  <d:prop><d:getetag/></d:prop>
</d:sync-collection>"""

    fun multiget(hrefs: List<String>): String = buildString {
        append("""<?xml version="1.0" encoding="utf-8"?>""")
        append("""<c:calendar-multiget xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">""")
        append("<d:prop><d:getetag/><c:calendar-data/></d:prop>")
        for (h in hrefs) append("<d:href>").append(esc(h)).append("</d:href>")
        append("</c:calendar-multiget>")
    }

    fun esc(s: String) = s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")

    private fun parse(xml: String): Element {
        val f = DocumentBuilderFactory.newInstance()
        f.isNamespaceAware = true
        runCatching { f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true) }
        f.isExpandEntityReferences = false
        return f.newDocumentBuilder().parse(InputSource(StringReader(xml))).documentElement
    }

    private fun Element.children(ns: String, local: String): List<Element> {
        val out = ArrayList<Element>()
        val nodes = childNodes
        for (i in 0 until nodes.length) {
            val n = nodes.item(i)
            if (n.nodeType == Node.ELEMENT_NODE && n.namespaceURI == ns && n.localName == local) out.add(n as Element)
        }
        return out
    }

    private fun Element.child(ns: String, local: String): Element? = children(ns, local).firstOrNull()

    private fun Element.descendants(ns: String, local: String): List<Element> {
        val list = getElementsByTagNameNS(ns, local)
        return (0 until list.length).map { list.item(it) as Element }
    }

    private fun statusCode(text: String?): Int? =
        text?.trim()?.split(' ')?.getOrNull(1)?.toIntOrNull()

    /** One `<response>`: href, its own status (for whole-resource answers), and the props that came back with 200. */
    private class Resp(val href: String, val status: Int?, val props: List<Element>)

    private fun responses(xml: String): List<Resp> =
        parse(xml).children(DAV, "response").mapNotNull { r ->
            val href = r.child(DAV, "href")?.textContent?.trim() ?: return@mapNotNull null
            val props = r.children(DAV, "propstat").filter {
                (statusCode(it.child(DAV, "status")?.textContent) ?: 200) in 200..299
            }.mapNotNull { it.child(DAV, "prop") }
            Resp(href, statusCode(r.child(DAV, "status")?.textContent), props)
        }

    private fun Resp.prop(ns: String, local: String): Element? =
        props.firstNotNullOfOrNull { it.child(ns, local) }

    /** `#RRGGBB` or `#RRGGBBAA` to ARGB. */
    fun color(value: String?): Int? {
        val v = value?.trim()?.removePrefix("#") ?: return null
        if (v.length != 6 && v.length != 8) return null
        val rgb = v.substring(0, 6).toLongOrNull(16) ?: return null
        return (0xFF000000L or rgb).toInt()
    }

    fun parseCalendars(xml: String): List<RemoteCalendar> = responses(xml).mapNotNull { r ->
        val type = r.prop(DAV, "resourcetype") ?: return@mapNotNull null
        if (type.child(CALDAV, "calendar") == null) return@mapNotNull null
        val privileges = r.prop(DAV, "current-user-privilege-set")
        val writable = privileges == null || listOf("write", "write-content", "all").any {
            privileges.descendants(DAV, it).isNotEmpty()
        }
        RemoteCalendar(
            href = r.href,
            name = r.prop(DAV, "displayname")?.textContent?.trim().orEmpty().ifEmpty { "Homy" },
            color = color(r.prop(APPLE, "calendar-color")?.textContent),
            writable = writable,
        )
    }

    fun parseBooks(xml: String): List<RemoteBook> = responses(xml).mapNotNull { r ->
        val type = r.prop(DAV, "resourcetype") ?: return@mapNotNull null
        if (type.child(CARDDAV, "addressbook") == null) return@mapNotNull null
        val privileges = r.prop(DAV, "current-user-privilege-set")
        val writable = privileges == null || listOf("write", "write-content", "all").any {
            privileges.descendants(DAV, it).isNotEmpty()
        }
        RemoteBook(
            href = r.href,
            name = r.prop(DAV, "displayname")?.textContent?.trim().orEmpty().ifEmpty { "Homy" },
            writable = writable,
        )
    }

    fun parseChanges(xml: String): Changes {
        val root = parse(xml)
        val changed = ArrayList<Etagged>()
        val deleted = ArrayList<String>()
        for (r in responses(xml)) {
            if (r.status == 404) deleted.add(r.href)
            else changed.add(Etagged(r.href, r.prop(DAV, "getetag")?.textContent?.trim()))
        }
        return Changes(changed, deleted, root.child(DAV, "sync-token")?.textContent?.trim())
    }

    fun parseMultiget(xml: String): List<Fetched> = responses(xml).mapNotNull { r ->
        val data = (r.prop(CALDAV, "calendar-data") ?: r.prop(CARDDAV, "address-data"))?.textContent
            ?: return@mapNotNull null
        Fetched(r.href, r.prop(DAV, "getetag")?.textContent?.trim(), data)
    }

    /** The last path segment, decoded: the object's name in its collection. */
    fun name(href: String): String =
        java.net.URLDecoder.decode(href.trimEnd('/').substringAfterLast('/').replace("+", "%2B"), "UTF-8")
}
