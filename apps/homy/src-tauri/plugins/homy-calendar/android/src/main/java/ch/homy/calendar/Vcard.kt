package ch.homy.calendar

/** A labeled value. Labels use Homy's keys (`mobile`, `home`, `work fax`, `spouse`…) or the text a member typed. */
data class Item(val label: String, val value: String)

data class PostalAddress(
    val label: String,
    val street: String = "",
    val city: String = "",
    val region: String = "",
    val postcode: String = "",
    val country: String = "",
)

/** The fields the phone's contacts keep; everything else rides along in the server's card. */
data class Card(
    val uid: String = "",
    val name: String = "",
    val prefix: String = "",
    val given: String = "",
    val middle: String = "",
    val family: String = "",
    val suffix: String = "",
    val nickname: String = "",
    val phoneticGiven: String = "",
    val phoneticFamily: String = "",
    val organization: String = "",
    val department: String = "",
    val title: String = "",
    val phones: List<Item> = emptyList(),
    val emails: List<Item> = emptyList(),
    val urls: List<Item> = emptyList(),
    val addresses: List<PostalAddress> = emptyList(),
    /** `YYYY-MM-DD`, or `--MM-DD` without a year. */
    val birthday: String? = null,
    /** Anniversaries and other dates, same format. */
    val dates: List<Item> = emptyList(),
    val related: List<Item> = emptyList(),
    val note: String = "",
    val photo: ByteArray? = null,
    /** An Apple group card: not a contact. */
    val group: Boolean = false,
) {
    override fun equals(other: Any?): Boolean =
        other is Card && copy(photo = null).toString() == other.copy(photo = null).toString() &&
            (photo?.contentEquals(other.photo ?: ByteArray(0)) ?: (other.photo == null))

    override fun hashCode(): Int = copy(photo = null).toString().hashCode()
}

/** vCard 3.0 for the contacts sync: no Android types, so it is unit tested. */
object Vcard {
    /** What [write] owns; other properties of the server's card are kept as they are. */
    private val MANAGED = setOf(
        "FN", "N", "NICKNAME", "X-PHONETIC-FIRST-NAME", "X-PHONETIC-LAST-NAME", "ORG", "TITLE",
        "TEL", "EMAIL", "URL", "ADR", "BDAY", "ANNIVERSARY", "X-ANNIVERSARY", "X-ABDATE",
        "X-ABRELATEDNAMES", "RELATED", "NOTE", "PHOTO",
    )
    private val ENVELOPE = setOf("BEGIN", "END", "VERSION", "PRODID", "REV")

    private class Line(val group: String?, val name: String, val params: List<Pair<String, String>>, val value: String) {
        fun types(): List<String> = params.filter { it.first == "type" }
            .flatMap { it.second.split(',') }.map { it.trim().trim('"').lowercase() }
        fun param(key: String): String? = params.firstOrNull { it.first == key }?.second?.trim('"')
    }

    fun unfold(text: String): List<String> {
        val out = ArrayList<String>()
        for (raw in text.removePrefix("\uFEFF").split('\n')) {
            val l = raw.removeSuffix("\r")
            if ((l.startsWith(" ") || l.startsWith("\t")) && out.isNotEmpty()) out[out.size - 1] = out.last() + l.substring(1)
            else if (l.isNotEmpty()) out.add(l)
        }
        return out
    }

    private fun parseLine(line: String): Line? {
        var quoted = false
        var split = -1
        for ((i, c) in line.withIndex()) {
            if (c == '"') quoted = !quoted
            else if (c == ':' && !quoted) { split = i; break }
        }
        if (split < 0) return null
        val head = line.substring(0, split).split(';')
        val full = head[0]
        val dot = full.lastIndexOf('.')
        val group = if (dot > 0) full.substring(0, dot).lowercase() else null
        val name = (if (dot > 0) full.substring(dot + 1) else full).uppercase()
        val params = head.drop(1).map { p ->
            val eq = p.indexOf('=')
            if (eq < 0) "type" to p else p.substring(0, eq).trim().lowercase() to p.substring(eq + 1)
        }
        return Line(group, name, params, line.substring(split + 1))
    }

    /** Split on unescaped `sep`, unescaping each part. */
    fun split(s: String, sep: Char): List<String> {
        val parts = arrayListOf(StringBuilder())
        var i = 0
        while (i < s.length) {
            val c = s[i]
            if (c == '\\' && i + 1 < s.length) {
                val n = s[i + 1]
                parts.last().append(if (n == 'n' || n == 'N') '\n' else n)
                i += 2
                continue
            }
            if (c == sep) parts.add(StringBuilder()) else parts.last().append(c)
            i++
        }
        return parts.map { it.toString() }
    }

    private fun unescape(s: String) = split(s, '\u0000').joinToString("").trim()

    fun escape(s: String) = s.replace("\\", "\\\\").replace(",", "\\,").replace(";", "\\;")
        .replace("\r\n", "\\n").replace("\n", "\\n")

    /** `_$!<Mobile>!$_` → `mobile`; a typed label stays. */
    fun labelFromApple(l: String): String {
        val t = l.trim()
        return if (t.startsWith("_\$!<") && t.endsWith(">!\$_")) t.substring(4, t.length - 4).lowercase() else t
    }

    private val APPLE_LABELS = mapOf(
        "anniversary" to "Anniversary", "other" to "Other", "spouse" to "Spouse", "partner" to "Partner",
        "child" to "Child", "mother" to "Mother", "father" to "Father", "parent" to "Parent",
        "brother" to "Brother", "sister" to "Sister", "friend" to "Friend", "assistant" to "Assistant",
        "manager" to "Manager", "homepage" to "HomePage",
    )

    private fun labelToApple(l: String): String = APPLE_LABELS[l]?.let { "_\$!<$it>!\$_" } ?: l

    private fun phoneLabel(t: List<String>): String = when {
        "fax" in t && "home" in t -> "home fax"
        "fax" in t && "work" in t -> "work fax"
        "fax" in t -> "fax"
        "iphone" in t -> "iphone"
        "cell" in t || "mobile" in t -> "mobile"
        "pager" in t -> "pager"
        "main" in t -> "main"
        "home" in t -> "home"
        "work" in t -> "work"
        "other" in t -> "other"
        else -> ""
    }

    private fun placeLabel(t: List<String>): String = when {
        "home" in t -> "home"
        "work" in t -> "work"
        "other" in t -> "other"
        else -> ""
    }

    /** `YYYY-MM-DD`, `YYYYMMDD`, `--MMDD` or `--MM-DD` (time dropped) → `YYYY-MM-DD` or `--MM-DD`. */
    fun date(v: String): String? {
        val d = v.trim().substringBefore('T')
        Regex("""^--(\d{2})-?(\d{2})$""").find(d)?.let { return "--${it.groupValues[1]}-${it.groupValues[2]}" }
        Regex("""^(\d{4})-?(\d{2})-?(\d{2})$""").find(d)?.let {
            val y = it.groupValues[1]
            // 1604 is the "no year" of Apple and Homy.
            return if (y == "1604") "--${it.groupValues[2]}-${it.groupValues[3]}" else "$y-${it.groupValues[2]}-${it.groupValues[3]}"
        }
        return null
    }

    private fun photo(l: Line): ByteArray? {
        val v = l.value.trim()
        if (v.startsWith("data:")) {
            val comma = v.indexOf(',')
            if (comma < 0 || !v.substring(0, comma).contains("base64")) return null
            return Base64.decode(v.substring(comma + 1))
        }
        val enc = l.param("encoding")?.lowercase()
        if (enc == "b" || enc == "base64") return Base64.decode(v)
        return null
    }

    /** The first card of `text`. */
    fun parse(text: String): Card {
        var c = Card()
        val labels = HashMap<String, String>()
        // Where a grouped item went, to give it its X-ABLabel: (group, list, index).
        val slots = ArrayList<Triple<String, String, Int>>()
        val phones = ArrayList<Item>()
        val emails = ArrayList<Item>()
        val urls = ArrayList<Item>()
        val addresses = ArrayList<PostalAddress>()
        val dates = ArrayList<Item>()
        val related = ArrayList<Item>()
        var inside = false
        for (raw in unfold(text)) {
            val l = parseLine(raw) ?: continue
            if (l.name == "BEGIN" && l.value.equals("VCARD", true)) { inside = true; continue }
            if (l.name == "END" && l.value.equals("VCARD", true)) break
            if (!inside) continue
            fun slot(list: String, index: Int) { l.group?.let { slots.add(Triple(it, list, index)) } }
            when (l.name) {
                "FN" -> c = c.copy(name = unescape(l.value))
                "N" -> {
                    val p = split(l.value, ';').map { it.trim() }
                    c = c.copy(
                        family = p.getOrElse(0) { "" }, given = p.getOrElse(1) { "" }, middle = p.getOrElse(2) { "" },
                        prefix = p.getOrElse(3) { "" }, suffix = p.getOrElse(4) { "" },
                    )
                }
                "NICKNAME" -> c = c.copy(nickname = unescape(l.value))
                "X-PHONETIC-FIRST-NAME" -> c = c.copy(phoneticGiven = unescape(l.value))
                "X-PHONETIC-LAST-NAME" -> c = c.copy(phoneticFamily = unescape(l.value))
                "ORG" -> {
                    val p = split(l.value, ';').map { it.trim() }
                    c = c.copy(organization = p.getOrElse(0) { "" }, department = p.drop(1).filter { it.isNotEmpty() }.joinToString(", "))
                }
                "TITLE" -> c = c.copy(title = unescape(l.value))
                "TEL" -> { phones.add(Item(phoneLabel(l.types()), unescape(l.value).removePrefix("tel:"))); slot("tel", phones.size - 1) }
                "EMAIL" -> { emails.add(Item(placeLabel(l.types()), unescape(l.value).removePrefix("mailto:"))); slot("email", emails.size - 1) }
                "URL" -> {
                    val t = l.types()
                    urls.add(Item(if ("homepage" in t) "homepage" else placeLabel(t), unescape(l.value)))
                    slot("url", urls.size - 1)
                }
                "ADR" -> {
                    val p = split(l.value, ';').map { it.trim() }
                    val street = listOf(p.getOrElse(0) { "" }, p.getOrElse(1) { "" }, p.getOrElse(2) { "" })
                        .filter { it.isNotEmpty() }.joinToString("\n")
                    addresses.add(
                        PostalAddress(
                            placeLabel(l.types()), street, p.getOrElse(3) { "" }, p.getOrElse(4) { "" },
                            p.getOrElse(5) { "" }, p.getOrElse(6) { "" },
                        ),
                    )
                    slot("adr", addresses.size - 1)
                }
                "BDAY" -> c = c.copy(birthday = date(l.value))
                "ANNIVERSARY", "X-ANNIVERSARY" -> date(l.value)?.let { dates.add(Item("anniversary", it)); slot("date", dates.size - 1) }
                "X-ABDATE" -> date(l.value)?.let { dates.add(Item("", it)); slot("date", dates.size - 1) }
                "X-ABRELATEDNAMES", "RELATED" -> {
                    val v = unescape(l.value)
                    if (!v.startsWith("urn:uuid:")) {
                        val t = l.types().firstOrNull { it != "pref" && it != "text" } ?: ""
                        related.add(Item(t, v))
                        slot("related", related.size - 1)
                    }
                }
                "NOTE" -> c = c.copy(note = unescape(l.value))
                "UID" -> c = c.copy(uid = l.value.trim().removePrefix("urn:uuid:"))
                "PHOTO" -> if (c.photo == null) c = c.copy(photo = photo(l))
                "X-ADDRESSBOOKSERVER-KIND" -> c = c.copy(group = l.value.trim().equals("group", true))
                "KIND" -> if (l.value.trim().equals("group", true)) c = c.copy(group = true)
                "X-ABLABEL" -> l.group?.let { labels[it] = labelFromApple(unescape(l.value)) }
            }
        }
        for ((g, list, i) in slots) {
            val label = labels[g] ?: continue
            when (list) {
                "tel" -> phones[i] = phones[i].copy(label = label)
                "email" -> emails[i] = emails[i].copy(label = label)
                "url" -> urls[i] = urls[i].copy(label = label)
                "adr" -> addresses[i] = addresses[i].copy(label = label)
                "date" -> dates[i] = dates[i].copy(label = label)
                "related" -> related[i] = related[i].copy(label = label)
            }
        }
        return c.copy(phones = phones, emails = emails, urls = urls, addresses = addresses, dates = dates, related = related)
    }

    /** The card without inline photos: what is kept on the phone between syncs. */
    fun withoutPhoto(text: String): String = buildString {
        for (raw in unfold(text)) {
            val l = parseLine(raw)
            if (l != null && l.name == "PHOTO" && photo(l) != null) continue
            append(raw).append("\r\n")
        }
    }

    private fun fold(line: String, out: StringBuilder) {
        var count = 0
        for (ch in line) {
            val len = ch.toString().toByteArray(Charsets.UTF_8).size
            if (count + len > 75) {
                out.append("\r\n ")
                count = 1
            }
            out.append(ch)
            count += len
        }
        out.append("\r\n")
    }

    private val PHONE_TYPES = mapOf(
        "mobile" to "CELL", "iphone" to "IPHONE,CELL", "home" to "HOME", "work" to "WORK", "main" to "MAIN",
        "pager" to "PAGER", "home fax" to "HOME,FAX", "work fax" to "WORK,FAX", "fax" to "FAX", "other" to "OTHER",
    )
    private val PLACE_TYPES = mapOf("home" to "HOME", "work" to "WORK", "other" to "OTHER")

    /**
     * The card as vCard 3.0. `base` is the server's last card for this contact: its properties
     * this sync doesn't manage (and its UID) are kept.
     */
    fun write(card: Card, base: String?): String {
        val kept = ArrayList<String>()
        var uid: String? = null
        if (base != null) {
            val lines = unfold(base).mapNotNull { raw -> parseLine(raw)?.let { raw to it } }
            val managedGroups = lines.filter { it.second.group != null && it.second.name in MANAGED }
                .map { it.second.group }.toSet()
            var inside = false
            for ((raw, l) in lines) {
                if (l.name == "BEGIN" && l.value.equals("VCARD", true)) { inside = true; continue }
                if (l.name == "END" && l.value.equals("VCARD", true)) break
                if (!inside || l.name in ENVELOPE || l.name in MANAGED) continue
                if (l.group != null && l.group in managedGroups) continue
                if (l.name == "UID") { uid = l.value.trim(); continue }
                kept.add(raw)
            }
        }
        val out = StringBuilder()
        var item = 0
        fun line(l: String) = fold(l, out)
        fun labeled(prop: String, types: String?, label: String, value: String) {
            if (types != null || label.isEmpty()) {
                line(if (types.isNullOrEmpty()) "$prop:$value" else "$prop;TYPE=$types:$value")
            } else {
                item++
                line("item$item.$prop:$value")
                line("item$item.X-ABLabel:${escape(labelToApple(label))}")
            }
        }
        line("BEGIN:VCARD")
        line("VERSION:3.0")
        line("PRODID:-//Homy//Android//EN")
        line("UID:${uid ?: card.uid}")
        val fn = card.name.ifBlank {
            listOf(card.prefix, card.given, card.middle, card.family, card.suffix).filter { it.isNotBlank() }
                .joinToString(" ").ifBlank { card.organization }
        }
        line("FN:${escape(fn)}")
        line(
            "N:" + listOf(card.family, card.given, card.middle, card.prefix, card.suffix)
                .joinToString(";") { escape(it) },
        )
        if (card.nickname.isNotBlank()) line("NICKNAME:${escape(card.nickname)}")
        if (card.phoneticGiven.isNotBlank()) line("X-PHONETIC-FIRST-NAME:${escape(card.phoneticGiven)}")
        if (card.phoneticFamily.isNotBlank()) line("X-PHONETIC-LAST-NAME:${escape(card.phoneticFamily)}")
        if (card.organization.isNotBlank() || card.department.isNotBlank()) {
            line("ORG:${escape(card.organization)}" + if (card.department.isNotBlank()) ";${escape(card.department)}" else "")
        }
        if (card.title.isNotBlank()) line("TITLE:${escape(card.title)}")
        for (p in card.phones) labeled("TEL", PHONE_TYPES[p.label] ?: if (p.label.isEmpty()) "" else null, p.label, escape(p.value))
        for (e in card.emails) {
            val t = PLACE_TYPES[e.label]
            labeled("EMAIL", if (t != null) "INTERNET,$t" else if (e.label.isEmpty()) "INTERNET" else null, e.label, escape(e.value))
        }
        for (u in card.urls) labeled("URL", PLACE_TYPES[u.label] ?: if (u.label.isEmpty()) "" else null, u.label, escape(u.value))
        for (a in card.addresses) {
            val v = listOf("", "", a.street, a.city, a.region, a.postcode, a.country).joinToString(";") { escape(it) }
            labeled("ADR", PLACE_TYPES[a.label] ?: if (a.label.isEmpty()) "" else null, a.label, v)
        }
        card.birthday?.let { line("BDAY:${if (it.startsWith("--")) "--" + it.drop(2).replace("-", "") else it}") }
        for (d in card.dates) {
            val v = if (d.value.startsWith("--")) "--" + d.value.drop(2).replace("-", "") else d.value
            if (d.label.isEmpty()) line("X-ABDATE:$v") else labeled("X-ABDATE", null, d.label, v)
        }
        for (r in card.related) {
            if (r.label.isEmpty()) line("X-ABRELATEDNAMES:${escape(r.value)}")
            else labeled("X-ABRELATEDNAMES", null, r.label, escape(r.value))
        }
        if (card.note.isNotBlank()) line("NOTE:${escape(card.note)}")
        card.photo?.let { line("PHOTO;ENCODING=b;TYPE=JPEG:${Base64.encode(it)}") }
        for (k in kept) line(k)
        line("END:VCARD")
        return out.toString()
    }
}

/** Base64 without `java.util.Base64` (API 26) or Android's (not in unit tests). */
object Base64 {
    private const val CHARS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"

    fun encode(b: ByteArray): String = buildString {
        var i = 0
        while (i < b.size) {
            val n = (b[i].toInt() and 0xFF shl 16) or
                ((if (i + 1 < b.size) b[i + 1].toInt() and 0xFF else 0) shl 8) or
                (if (i + 2 < b.size) b[i + 2].toInt() and 0xFF else 0)
            append(CHARS[n shr 18 and 63]).append(CHARS[n shr 12 and 63])
            append(if (i + 1 < b.size) CHARS[n shr 6 and 63] else '=')
            append(if (i + 2 < b.size) CHARS[n and 63] else '=')
            i += 3
        }
    }

    fun decode(s: String): ByteArray? {
        val out = java.io.ByteArrayOutputStream()
        var buf = 0
        var bits = 0
        for (c in s) {
            if (c == '=' ) break
            val v = when (c) {
                in 'A'..'Z' -> c - 'A'
                in 'a'..'z' -> c - 'a' + 26
                in '0'..'9' -> c - '0' + 52
                '+', '-' -> 62
                '/', '_' -> 63
                ' ', '\t', '\r', '\n' -> continue
                else -> return null
            }
            buf = (buf shl 6) or v
            bits += 6
            if (bits >= 8) {
                bits -= 8
                out.write(buf shr bits and 0xFF)
            }
        }
        return out.toByteArray()
    }
}
