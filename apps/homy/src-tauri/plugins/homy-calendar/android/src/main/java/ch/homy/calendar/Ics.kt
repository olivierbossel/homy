package ch.homy.calendar

import java.text.SimpleDateFormat
import java.util.Locale
import java.util.TimeZone
import java.util.UUID

/**
 * One VEVENT, as the phone's calendar stores it. Times are epoch milliseconds; an all-day event
 * starts at UTC midnight of its first day, as `CalendarContract` wants.
 */
data class Ev(
    val uid: String,
    val title: String = "",
    val location: String = "",
    val description: String = "",
    val start: Long,
    /** Exclusive end. */
    val end: Long,
    val allDay: Boolean = false,
    /** IANA zone of the start; "UTC" for all-day events. */
    val tz: String = "UTC",
    val rrule: String? = null,
    val exdates: List<Long> = emptyList(),
    /** Minutes before the start. */
    val reminders: List<Int> = emptyList(),
    /** The occurrence of the series this one replaces, for a changed occurrence. */
    val recurrenceId: Long? = null,
    val cancelled: Boolean = false,
)

/** Reading and writing iCalendar (RFC 5545) for the sync adapter: only what the phone keeps. */
object Ics {
    private val UTC: TimeZone = TimeZone.getTimeZone("UTC")

    private class Prop(val name: String, val params: Map<String, String>, val value: String)

    /** Lines with continuation lines joined. */
    private fun unfold(text: String): List<String> {
        val out = ArrayList<String>()
        for (raw in text.replace("\r\n", "\n").replace('\r', '\n').split('\n')) {
            if ((raw.startsWith(" ") || raw.startsWith("\t")) && out.isNotEmpty()) {
                out[out.size - 1] = out.last() + raw.substring(1)
            } else if (raw.isNotEmpty()) {
                out.add(raw)
            }
        }
        return out
    }

    private fun prop(line: String): Prop? {
        // The value starts at the first ':' outside a quoted parameter.
        var quoted = false
        var colon = -1
        for (i in line.indices) {
            val c = line[i]
            if (c == '"') quoted = !quoted
            if (c == ':' && !quoted) {
                colon = i
                break
            }
        }
        if (colon < 0) return null
        val head = line.substring(0, colon).split(';')
        val params = HashMap<String, String>()
        for (p in head.drop(1)) {
            val eq = p.indexOf('=')
            if (eq > 0) params[p.substring(0, eq).uppercase()] = p.substring(eq + 1).trim('"')
        }
        return Prop(head[0].uppercase(), params, line.substring(colon + 1))
    }

    fun unescape(v: String): String {
        val sb = StringBuilder()
        var i = 0
        while (i < v.length) {
            val c = v[i]
            if (c == '\\' && i + 1 < v.length) {
                when (val n = v[i + 1]) {
                    'n', 'N' -> sb.append('\n')
                    else -> sb.append(n)
                }
                i += 2
            } else {
                sb.append(c)
                i++
            }
        }
        return sb.toString()
    }

    fun escape(v: String): String =
        v.replace("\\", "\\\\").replace(";", "\\;").replace(",", "\\,")
            .replace("\r\n", "\\n").replace("\n", "\\n")

    private fun zone(id: String?): TimeZone {
        if (id == null) return TimeZone.getDefault()
        val tz = TimeZone.getTimeZone(id)
        // Unknown ids come back as GMT; a floating time in the phone's zone is closer.
        return if (tz.id == "GMT" && id != "GMT") TimeZone.getDefault() else tz
    }

    private fun fmt(pattern: String, tz: TimeZone) =
        SimpleDateFormat(pattern, Locale.US).apply { timeZone = tz; isLenient = false }

    /** A DATE or DATE-TIME value: epoch ms, whether it is a date, and the zone it was in. */
    data class Time(val ms: Long, val date: Boolean, val tz: String)

    fun parseTime(value: String, tzid: String?, valueType: String?): Time? {
        val v = value.trim()
        return runCatching {
            when {
                valueType == "DATE" || (v.length == 8 && v.all { it.isDigit() }) ->
                    Time(fmt("yyyyMMdd", UTC).parse(v)!!.time, true, "UTC")
                v.endsWith("Z") -> Time(fmt("yyyyMMdd'T'HHmmss'Z'", UTC).parse(v)!!.time, false, "UTC")
                else -> {
                    val tz = zone(tzid)
                    Time(fmt("yyyyMMdd'T'HHmmss", tz).parse(v)!!.time, false, tz.id)
                }
            }
        }.getOrNull()
    }

    /** An ISO 8601 / RFC 5545 duration in seconds (negative before), or null. */
    fun parseDuration(value: String): Long? {
        val m = Regex("^([+-])?P(?:(\\d+)W)?(?:(\\d+)D)?(?:T(?:(\\d+)H)?(?:(\\d+)M)?(?:(\\d+)S)?)?$")
            .matchEntire(value.trim().uppercase()) ?: return null
        val g = m.groupValues
        if (g.drop(2).all { it.isEmpty() }) return null
        fun n(i: Int) = g[i].ifEmpty { "0" }.toLong()
        val secs = n(2) * 604800 + n(3) * 86400 + n(4) * 3600 + n(5) * 60 + n(6)
        return if (g[1] == "-") -secs else secs
    }

    /** The events of a calendar object; the series (no RECURRENCE-ID) first. */
    fun parse(text: String): List<Ev> {
        val events = ArrayList<Ev>()
        var props: MutableList<Prop>? = null
        val alarms = ArrayList<Int>()
        var alarm: MutableList<Prop>? = null
        for (line in unfold(text)) {
            val p = prop(line) ?: continue
            when {
                p.name == "BEGIN" && p.value.equals("VEVENT", true) -> {
                    props = ArrayList(); alarms.clear()
                }
                p.name == "BEGIN" && p.value.equals("VALARM", true) && props != null -> alarm = ArrayList()
                p.name == "END" && p.value.equals("VALARM", true) && alarm != null -> {
                    alarmMinutes(alarm)?.let { alarms.add(it) }
                    alarm = null
                }
                p.name == "END" && p.value.equals("VEVENT", true) && props != null -> {
                    toEvent(props, alarms)?.let { events.add(it) }
                    props = null
                }
                alarm != null -> alarm.add(p)
                props != null -> props.add(p)
            }
        }
        return events.sortedBy { if (it.recurrenceId == null) 0 else 1 }
    }

    private fun alarmMinutes(props: List<Prop>): Int? {
        val trigger = props.firstOrNull { it.name == "TRIGGER" } ?: return null
        if (trigger.params["VALUE"] == "DATE-TIME" || trigger.params["RELATED"] == "END") return null
        val secs = parseDuration(trigger.value) ?: return null
        return if (secs > 0) null else ((-secs) / 60).toInt()
    }

    private fun toEvent(props: List<Prop>, alarms: List<Int>): Ev? {
        fun one(n: String) = props.firstOrNull { it.name == n }
        fun text(n: String) = one(n)?.let { unescape(it.value) } ?: ""
        val dtStart = one("DTSTART") ?: return null
        val start = parseTime(dtStart.value, dtStart.params["TZID"], dtStart.params["VALUE"]) ?: return null
        val end = one("DTEND")?.let { parseTime(it.value, it.params["TZID"], it.params["VALUE"]) }?.ms
            ?: one("DURATION")?.let { parseDuration(it.value) }?.let { start.ms + it * 1000 }
            ?: (start.ms + if (start.date) 86_400_000L else 0L)
        val exdates = props.filter { it.name == "EXDATE" }.flatMap { p ->
            p.value.split(',').mapNotNull { parseTime(it, p.params["TZID"], p.params["VALUE"])?.ms }
        }
        val rid = one("RECURRENCE-ID")
        return Ev(
            uid = text("UID").ifEmpty { UUID.randomUUID().toString() },
            title = text("SUMMARY"),
            location = text("LOCATION"),
            description = text("DESCRIPTION"),
            start = start.ms,
            end = maxOf(end, start.ms),
            allDay = start.date,
            tz = start.tz,
            rrule = one("RRULE")?.value?.removePrefix("RRULE:"),
            exdates = exdates,
            reminders = alarms.distinct().sorted(),
            recurrenceId = rid?.let { parseTime(it.value, it.params["TZID"], it.params["VALUE"])?.ms },
            cancelled = one("STATUS")?.value.equals("CANCELLED", true),
        )
    }

    // ------------------------------------------------------------------ writing

    private fun timeProp(name: String, ms: Long, allDay: Boolean, tz: String): String = when {
        allDay -> "$name;VALUE=DATE:${fmt("yyyyMMdd", UTC).format(ms)}"
        tz == "UTC" || tz == "GMT" -> "$name:${fmt("yyyyMMdd'T'HHmmss'Z'", UTC).format(ms)}"
        else -> "$name;TZID=$tz:${fmt("yyyyMMdd'T'HHmmss", zone(tz)).format(ms)}"
    }

    /** Lines longer than 75 octets continue on the next line, without splitting a character. */
    fun fold(line: String): String {
        val out = StringBuilder()
        var bytes = 0
        var i = 0
        while (i < line.length) {
            val cp = line.codePointAt(i)
            val len = String(Character.toChars(cp)).toByteArray(Charsets.UTF_8).size
            if (bytes + len > 75) {
                out.append("\r\n ")
                bytes = 1
            }
            out.appendCodePoint(cp)
            bytes += len
            i += Character.charCount(cp)
        }
        return out.toString()
    }

    private fun eventLines(e: Ev, stamp: Long): List<String> {
        val l = ArrayList<String>()
        l.add("BEGIN:VEVENT")
        l.add("UID:${e.uid}")
        l.add("DTSTAMP:${fmt("yyyyMMdd'T'HHmmss'Z'", UTC).format(stamp)}")
        e.recurrenceId?.let { l.add(timeProp("RECURRENCE-ID", it, e.allDay, e.tz)) }
        l.add(timeProp("DTSTART", e.start, e.allDay, e.tz))
        l.add(timeProp("DTEND", e.end, e.allDay, e.tz))
        l.add("SUMMARY:${escape(e.title)}")
        if (e.location.isNotEmpty()) l.add("LOCATION:${escape(e.location)}")
        if (e.description.isNotEmpty()) l.add("DESCRIPTION:${escape(e.description)}")
        if (e.cancelled) l.add("STATUS:CANCELLED")
        if (e.recurrenceId == null) {
            e.rrule?.let { l.add("RRULE:$it") }
            for (x in e.exdates.distinct().sorted()) l.add(timeProp("EXDATE", x, e.allDay, e.tz))
        }
        for (m in e.reminders.distinct().sorted()) {
            l.add("BEGIN:VALARM")
            l.add("ACTION:DISPLAY")
            l.add("DESCRIPTION:${escape(e.title)}")
            l.add("TRIGGER:-PT${m}M")
            l.add("END:VALARM")
        }
        l.add("END:VEVENT")
        return l
    }

    /** A calendar object: the series and its changed occurrences. */
    fun write(events: List<Ev>, stamp: Long = System.currentTimeMillis()): String {
        val l = ArrayList<String>()
        l.add("BEGIN:VCALENDAR")
        l.add("VERSION:2.0")
        l.add("PRODID:-//Homy//Android//EN")
        for (e in events) l.addAll(eventLines(e, stamp))
        l.add("END:VCALENDAR")
        return l.joinToString("") { fold(it) + "\r\n" }
    }

    /** Android's EXDATE column: comma-separated UTC times (or a TZID-prefixed list). */
    fun parseExdateColumn(value: String?, tz: String): List<Long> {
        if (value.isNullOrBlank()) return emptyList()
        return value.split('\n').flatMap { line ->
            var tzid: String? = tz
            var list = line
            if (line.startsWith("TZID=")) {
                val semi = line.indexOf(';')
                if (semi > 0) {
                    tzid = line.substring(5, semi)
                    list = line.substring(semi + 1)
                }
            }
            list.split(',').mapNotNull { parseTime(it, tzid, null)?.ms }
        }
    }

    fun exdateColumn(list: List<Long>): String? =
        if (list.isEmpty()) null
        else list.distinct().sorted().joinToString(",") { fmt("yyyyMMdd'T'HHmmss'Z'", UTC).format(it) }

    /** Android's DURATION column for a repeating event. */
    fun durationColumn(e: Ev): String {
        val secs = (e.end - e.start) / 1000
        return if (e.allDay && secs % 86400 == 0L) "P${maxOf(1, secs / 86400)}D" else "P${secs}S"
    }
}
