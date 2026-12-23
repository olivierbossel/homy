package ch.homy.calendar

import android.accounts.Account
import android.content.ContentProviderClient
import android.content.ContentUris
import android.content.ContentValues
import android.content.SyncResult
import android.database.Cursor
import android.net.Uri
import android.provider.CalendarContract.Calendars
import android.provider.CalendarContract.Events
import android.provider.CalendarContract.Reminders
import android.util.Log
import java.io.IOException
import java.util.UUID

/**
 * One sync of the Homy account: calendars, then what changed on the phone goes up, then what
 * changed on the server comes down. The server wins conflicts.
 *
 * Local rows: a calendar's `_SYNC_ID` is its collection href and `CAL_SYNC1` its sync token. A
 * series' `_SYNC_ID` is its object name and `SYNC_DATA1` its ETag; changed occurrences point at
 * it with `ORIGINAL_SYNC_ID`/`ORIGINAL_ID` and `ORIGINAL_INSTANCE_TIME`.
 */
class CalendarSync(
    private val account: Account,
    private val provider: ContentProviderClient,
    private val dav: DavClient,
    private val result: SyncResult,
) {
    private fun Uri.asSyncAdapter(): Uri = buildUpon()
        .appendQueryParameter(android.provider.CalendarContract.CALLER_IS_SYNCADAPTER, "true")
        .appendQueryParameter(Calendars.ACCOUNT_NAME, account.name)
        .appendQueryParameter(Calendars.ACCOUNT_TYPE, account.type)
        .build()

    private val calendarsUri = Calendars.CONTENT_URI.asSyncAdapter()
    private val eventsUri = Events.CONTENT_URI.asSyncAdapter()
    private val remindersUri = Reminders.CONTENT_URI.asSyncAdapter()

    private class LocalCalendar(val id: Long, val href: String, val token: String?)

    fun run() {
        val remote = dav.calendars()
        val local = localCalendars()
        for (c in local.values) {
            if (remote.none { it.href == c.href }) {
                provider.delete(ContentUris.withAppendedId(calendarsUri, c.id), null, null)
                result.stats.numDeletes++
            }
        }
        for (r in remote) {
            val id = upsertCalendar(r, local[r.href]?.id)
            try {
                if (r.writable) upload(id, r.href)
                download(id, r.href, local[r.href]?.token)
            } catch (e: AuthException) {
                throw e
            } catch (e: IOException) {
                Log.w(TAG, "sync of ${r.href} failed", e)
                result.stats.numIoExceptions++
            }
        }
    }

    // ---------------------------------------------------------------- calendars

    private fun localCalendars(): Map<String, LocalCalendar> {
        val out = HashMap<String, LocalCalendar>()
        provider.query(
            calendarsUri, arrayOf(Calendars._ID, Calendars._SYNC_ID, Calendars.CAL_SYNC1),
            "${Calendars.ACCOUNT_NAME} = ? AND ${Calendars.ACCOUNT_TYPE} = ?",
            arrayOf(account.name, account.type), null,
        )?.use { c ->
            while (c.moveToNext()) {
                val href = c.getString(1) ?: continue
                out[href] = LocalCalendar(c.getLong(0), href, c.getString(2))
            }
        }
        return out
    }

    private fun upsertCalendar(r: RemoteCalendar, id: Long?): Long {
        val v = ContentValues().apply {
            put(Calendars.NAME, r.name)
            put(Calendars.CALENDAR_DISPLAY_NAME, r.name)
            put(Calendars.CALENDAR_COLOR, r.color ?: DEFAULT_COLOR)
            put(
                Calendars.CALENDAR_ACCESS_LEVEL,
                if (r.writable) Calendars.CAL_ACCESS_OWNER else Calendars.CAL_ACCESS_READ,
            )
            put(Calendars.OWNER_ACCOUNT, account.name)
            put(Calendars.ALLOWED_REMINDERS, "${Reminders.METHOD_ALERT}")
            put(Calendars.SYNC_EVENTS, 1)
        }
        if (id != null) {
            provider.update(ContentUris.withAppendedId(calendarsUri, id), v, null, null)
            return id
        }
        v.put(Calendars.ACCOUNT_NAME, account.name)
        v.put(Calendars.ACCOUNT_TYPE, account.type)
        v.put(Calendars._SYNC_ID, r.href)
        v.put(Calendars.VISIBLE, 1)
        v.put(Calendars.CALENDAR_TIME_ZONE, java.util.TimeZone.getDefault().id)
        val uri = provider.insert(calendarsUri, v) ?: throw IOException("could not add calendar")
        result.stats.numInserts++
        return ContentUris.parseId(uri)
    }

    private fun saveToken(id: Long, token: String?) {
        val v = ContentValues().apply { put(Calendars.CAL_SYNC1, token) }
        provider.update(ContentUris.withAppendedId(calendarsUri, id), v, null, null)
    }

    // ---------------------------------------------------------------- local rows

    private class Row(
        val id: Long,
        val syncId: String?,
        val etag: String?,
        val originalId: Long?,
        val originalInstance: Long?,
        val deleted: Boolean,
        val dirty: Boolean,
        val ev: Ev,
    )

    private val columns = arrayOf(
        Events._ID, Events._SYNC_ID, Events.SYNC_DATA1, Events.ORIGINAL_ID, Events.ORIGINAL_INSTANCE_TIME,
        Events.DELETED, Events.DIRTY, Events.UID_2445, Events.TITLE, Events.EVENT_LOCATION,
        Events.DESCRIPTION, Events.DTSTART, Events.DTEND, Events.DURATION, Events.ALL_DAY,
        Events.EVENT_TIMEZONE, Events.RRULE, Events.EXDATE, Events.STATUS,
    )

    private fun Cursor.str(i: Int): String? = if (isNull(i)) null else getString(i)
    private fun Cursor.long(i: Int): Long? = if (isNull(i)) null else getLong(i)

    private fun rows(where: String, args: Array<String>): List<Row> {
        val out = ArrayList<Row>()
        provider.query(eventsUri, columns, where, args, null)?.use { c ->
            while (c.moveToNext()) {
                val id = c.getLong(0)
                val allDay = c.getInt(14) == 1
                val tz = if (allDay) "UTC" else c.str(15) ?: "UTC"
                val start = c.long(11) ?: continue
                val end = c.long(12)
                    ?: c.str(13)?.let { Ics.parseDuration(it) }?.let { start + it * 1000 }
                    ?: start
                out.add(
                    Row(
                        id = id, syncId = c.str(1), etag = c.str(2), originalId = c.long(3),
                        originalInstance = c.long(4), deleted = c.getInt(5) == 1, dirty = c.getInt(6) == 1,
                        ev = Ev(
                            uid = c.str(7) ?: "",
                            title = c.str(8) ?: "",
                            location = c.str(9) ?: "",
                            description = c.str(10) ?: "",
                            start = start,
                            end = end,
                            allDay = allDay,
                            tz = tz,
                            rrule = c.str(16),
                            exdates = Ics.parseExdateColumn(c.str(17), tz),
                            reminders = reminders(id),
                            recurrenceId = c.long(4),
                            cancelled = c.long(18)?.toInt() == Events.STATUS_CANCELED,
                        ),
                    ),
                )
            }
        }
        return out
    }

    private fun reminders(eventId: Long): List<Int> {
        val out = ArrayList<Int>()
        provider.query(
            remindersUri, arrayOf(Reminders.MINUTES, Reminders.METHOD),
            "${Reminders.EVENT_ID} = ?", arrayOf("$eventId"), null,
        )?.use { c ->
            while (c.moveToNext()) {
                val method = c.getInt(1)
                if (method == Reminders.METHOD_ALERT || method == Reminders.METHOD_DEFAULT) {
                    out.add(maxOf(0, c.getInt(0)))
                }
            }
        }
        return out.distinct().sorted()
    }

    // ---------------------------------------------------------------- upload

    private fun upload(calendarId: Long, calendarHref: String) {
        val cal = "${Events.CALENDAR_ID} = ?"
        // Deleted series: remove the object, then the rows.
        for (r in rows("$cal AND ${Events.DELETED} = 1 AND ${Events.ORIGINAL_ID} IS NULL", arrayOf("$calendarId"))) {
            if (r.syncId != null) {
                try {
                    dav.delete(href(calendarHref, r.syncId), r.etag)
                } catch (_: PreconditionException) {
                    // Changed on the server meanwhile: it comes back with the download.
                } catch (_: ForbiddenException) {
                }
            }
            deleteSeries(calendarId, r.id, r.syncId)
            result.stats.numDeletes++
        }
        // Each object with something dirty is written whole: series and changed occurrences.
        val dirty = rows("$cal AND ${Events.DIRTY} = 1", arrayOf("$calendarId"))
        val series = dirty.map { it.originalId ?: it.id }.toSet()
        for (sid in series) {
            val all = rows("$cal AND (${Events._ID} = ? OR ${Events.ORIGINAL_ID} = ?)", arrayOf("$calendarId", "$sid", "$sid"))
            val parent = all.firstOrNull { it.id == sid } ?: continue
            if (parent.deleted) continue
            val uid = parent.ev.uid.ifEmpty { UUID.randomUUID().toString() }
            val name = parent.syncId ?: "${UUID.randomUUID()}.ics"
            val exceptions = all.filter { it.originalId == sid }
            // A removed occurrence is an EXDATE; a changed one is its own VEVENT.
            val removed = exceptions.filter { it.deleted || it.ev.cancelled }.mapNotNull { it.originalInstance }
            val changed = exceptions.filter { !it.deleted && !it.ev.cancelled && it.originalInstance != null }
            val events = listOf(parent.ev.copy(uid = uid, exdates = parent.ev.exdates + removed)) +
                changed.map { it.ev.copy(uid = uid, allDay = parent.ev.allDay, tz = if (parent.ev.allDay) "UTC" else it.ev.tz) }
            try {
                val etag = dav.put(href(calendarHref, name), Ics.write(events), parent.syncId?.let { parent.etag })
                val v = ContentValues().apply {
                    put(Events._SYNC_ID, name)
                    put(Events.SYNC_DATA1, etag)
                    put(Events.UID_2445, uid)
                    put(Events.DIRTY, 0)
                }
                provider.update(ContentUris.withAppendedId(eventsUri, sid), v, null, null)
                for (x in exceptions) {
                    if (x.deleted) {
                        provider.delete(ContentUris.withAppendedId(eventsUri, x.id), null, null)
                    } else {
                        val xv = ContentValues().apply {
                            put(Events.ORIGINAL_SYNC_ID, name)
                            put(Events.DIRTY, 0)
                        }
                        provider.update(ContentUris.withAppendedId(eventsUri, x.id), xv, null, null)
                    }
                }
                result.stats.numUpdates++
            } catch (_: PreconditionException) {
                // The server's copy wins: forget the ETag so the download replaces the rows.
                forget(sid)
            } catch (_: ForbiddenException) {
                forget(sid)
            }
        }
    }

    private fun forget(seriesId: Long) {
        val v = ContentValues().apply {
            putNull(Events.SYNC_DATA1)
            put(Events.DIRTY, 0)
        }
        provider.update(ContentUris.withAppendedId(eventsUri, seriesId), v, null, null)
    }

    private fun href(calendarHref: String, name: String): String =
        calendarHref.trimEnd('/') + "/" + Uri.encode(name)

    // ---------------------------------------------------------------- download

    private fun download(calendarId: Long, calendarHref: String, token: String?) {
        var full = token == null
        val changes = try {
            dav.changes(calendarHref, token)
        } catch (_: TokenGoneException) {
            full = true
            dav.changes(calendarHref, null)
        }
        val known = HashMap<String, Row>()
        for (r in rows("${Events.CALENDAR_ID} = ? AND ${Events.ORIGINAL_ID} IS NULL AND ${Events._SYNC_ID} IS NOT NULL", arrayOf("$calendarId"))) {
            known[r.syncId!!] = r
        }
        for (href in changes.deleted) {
            val name = Dav.name(href)
            known[name]?.let { deleteSeries(calendarId, it.id, name); result.stats.numDeletes++ }
        }
        val wanted = changes.changed.filter { c ->
            val row = known[Dav.name(c.href)]
            // Skip what we already have, and what changed here since (it goes up next time).
            row == null || (row.etag != c.etag && !row.dirty)
        }
        for (f in dav.fetch(calendarHref, wanted.map { it.href })) {
            apply(calendarId, Dav.name(f.href), f.etag, f.data, known[Dav.name(f.href)]?.id)
        }
        if (full) {
            val present = changes.changed.map { Dav.name(it.href) }.toSet()
            for ((name, r) in known) {
                if (name !in present && !r.dirty) deleteSeries(calendarId, r.id, name)
            }
        }
        saveToken(calendarId, changes.token)
    }

    private fun deleteSeries(calendarId: Long, id: Long, name: String?) {
        provider.delete(
            eventsUri, "${Events.CALENDAR_ID} = ? AND ${Events.ORIGINAL_ID} = ?", arrayOf("$calendarId", "$id"),
        )
        if (name != null) {
            provider.delete(
                eventsUri, "${Events.CALENDAR_ID} = ? AND ${Events.ORIGINAL_SYNC_ID} = ?", arrayOf("$calendarId", name),
            )
        }
        provider.delete(ContentUris.withAppendedId(eventsUri, id), null, null)
    }

    private fun values(calendarId: Long, e: Ev): ContentValues = ContentValues().apply {
        put(Events.CALENDAR_ID, calendarId)
        put(Events.UID_2445, e.uid)
        put(Events.TITLE, e.title)
        put(Events.EVENT_LOCATION, e.location)
        put(Events.DESCRIPTION, e.description)
        put(Events.DTSTART, e.start)
        put(Events.ALL_DAY, if (e.allDay) 1 else 0)
        put(Events.EVENT_TIMEZONE, if (e.allDay) "UTC" else e.tz)
        // A repeating event has a DURATION and no DTEND.
        if (e.rrule != null && e.recurrenceId == null) {
            putNull(Events.DTEND)
            put(Events.DURATION, Ics.durationColumn(e))
            put(Events.RRULE, e.rrule)
            put(Events.EXDATE, Ics.exdateColumn(e.exdates))
        } else {
            put(Events.DTEND, e.end)
            putNull(Events.DURATION)
            putNull(Events.RRULE)
            putNull(Events.EXDATE)
        }
        put(Events.HAS_ALARM, if (e.reminders.isEmpty()) 0 else 1)
        put(Events.STATUS, if (e.cancelled) Events.STATUS_CANCELED else Events.STATUS_CONFIRMED)
        put(Events.DIRTY, 0)
    }

    private fun setReminders(eventId: Long, minutes: List<Int>) {
        provider.delete(remindersUri, "${Reminders.EVENT_ID} = ?", arrayOf("$eventId"))
        for (m in minutes) {
            provider.insert(
                remindersUri,
                ContentValues().apply {
                    put(Reminders.EVENT_ID, eventId)
                    put(Reminders.MINUTES, m)
                    put(Reminders.METHOD, Reminders.METHOD_ALERT)
                },
            )
        }
    }

    /** Replace the rows of one object with what the server has. */
    private fun apply(calendarId: Long, name: String, etag: String?, data: String, existing: Long?) {
        val events = Ics.parse(data)
        val series = events.firstOrNull { it.recurrenceId == null } ?: return
        val v = values(calendarId, series).apply {
            put(Events._SYNC_ID, name)
            put(Events.SYNC_DATA1, etag)
        }
        val id = if (existing != null) {
            provider.update(ContentUris.withAppendedId(eventsUri, existing), v, null, null)
            provider.delete(
                eventsUri, "${Events.CALENDAR_ID} = ? AND (${Events.ORIGINAL_ID} = ? OR ${Events.ORIGINAL_SYNC_ID} = ?)",
                arrayOf("$calendarId", "$existing", name),
            )
            result.stats.numUpdates++
            existing
        } else {
            val uri = provider.insert(eventsUri, v) ?: return
            result.stats.numInserts++
            ContentUris.parseId(uri)
        }
        setReminders(id, series.reminders)
        for (x in events.filter { it.recurrenceId != null }) {
            val xv = values(calendarId, x).apply {
                put(Events.ORIGINAL_SYNC_ID, name)
                put(Events.ORIGINAL_ID, id)
                put(Events.ORIGINAL_INSTANCE_TIME, x.recurrenceId)
                put(Events.ORIGINAL_ALL_DAY, if (series.allDay) 1 else 0)
            }
            val uri = provider.insert(eventsUri, xv) ?: continue
            setReminders(ContentUris.parseId(uri), x.reminders)
        }
    }

    companion object {
        const val TAG = "HomyCalendar"
        /** Violet, like Homy's default calendar color. */
        const val DEFAULT_COLOR = 0xFF7C3AED.toInt()
    }
}
