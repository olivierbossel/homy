package ch.homy.calendar

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class IcsTest {
    private val series = """
BEGIN:VCALENDAR
VERSION:2.0
BEGIN:VTIMEZONE
TZID:Europe/Zurich
END:VTIMEZONE
BEGIN:VEVENT
UID:abc
DTSTART;TZID=Europe/Zurich:20261223T090000
DTEND;TZID=Europe/Zurich:20261223T103000
SUMMARY:Choir\, then dinner
DESCRIPTION:Line one\nLine two
RRULE:FREQ=WEEKLY;COUNT=4
EXDATE;TZID=Europe/Zurich:20261230T090000
BEGIN:VALARM
ACTION:DISPLAY
TRIGGER:-PT15M
END:VALARM
BEGIN:VALARM
TRIGGER;RELATED=END:-PT5M
END:VALARM
BEGIN:VALARM
TRIGGER:-P1D
END:VALARM
END:VEVENT
BEGIN:VEVENT
UID:abc
RECURRENCE-ID;TZID=Europe/Zurich:20270106T090000
DTSTART;TZID=Europe/Zurich:20270106T100000
DURATION:PT1H
SUMMARY:Choir (later)
END:VEVENT
END:VCALENDAR
""".trimIndent()

    @Test
    fun parsesSeriesExceptionsAndAlarms() {
        val events = Ics.parse(series)
        assertEquals(2, events.size)
        val s = events[0]
        assertNull(s.recurrenceId)
        assertEquals("Choir, then dinner", s.title)
        assertEquals("Line one\nLine two", s.description)
        assertEquals("Europe/Zurich", s.tz)
        // 09:00 in Zurich in winter is 08:00 UTC.
        assertEquals(1798012800000L, s.start)
        assertEquals(90 * 60_000L, s.end - s.start)
        assertEquals("FREQ=WEEKLY;COUNT=4", s.rrule)
        assertEquals(listOf(1798012800000L + 7 * 86_400_000L), s.exdates)
        assertEquals(listOf(15, 1440), s.reminders)
        val x = events[1]
        assertEquals(1798012800000L + 14 * 86_400_000L, x.recurrenceId)
        assertEquals(3_600_000L, x.end - x.start)
    }

    @Test
    fun allDayEventsStartAtUtcMidnight() {
        val e = Ics.parse("BEGIN:VEVENT\nUID:d\nDTSTART;VALUE=DATE:20261224\nSUMMARY:Eve\nEND:VEVENT")[0]
        assertTrue(e.allDay)
        assertEquals("UTC", e.tz)
        assertEquals(1798070400000L, e.start)
        assertEquals(86_400_000L, e.end - e.start)
    }

    @Test
    fun roundTrips() {
        val events = Ics.parse(series)
        val again = Ics.parse(Ics.write(events, 0))
        assertEquals(events.map { it.copy(reminders = it.reminders) }, again)
        val text = Ics.write(events, 0)
        assertTrue(text.contains("DTSTART;TZID=Europe/Zurich:20261223T090000\r\n"))
        assertTrue(text.contains("RECURRENCE-ID;TZID=Europe/Zurich:20270106T090000\r\n"))
        assertTrue(text.contains("TRIGGER:-PT1440M\r\n"))
        assertTrue(text.contains("SUMMARY:Choir\\, then dinner\r\n"))
    }

    @Test
    fun foldsLongLinesByOctets() {
        val line = "SUMMARY:" + "é".repeat(60)
        val folded = Ics.fold(line)
        for (part in folded.split("\r\n")) assertTrue(part.toByteArray().size <= 75)
        assertEquals(line, folded.replace("\r\n ", ""))
    }

    @Test
    fun durations() {
        assertEquals(-900L, Ics.parseDuration("-PT15M"))
        assertEquals(-604800L, Ics.parseDuration("-P1W"))
        assertEquals(93_784L, Ics.parseDuration("P1DT2H3M4S"))
        assertEquals(0L, Ics.parseDuration("PT0S"))
        assertNull(Ics.parseDuration("P"))
    }

    @Test
    fun androidColumns() {
        val e = Ev(uid = "u", start = 0, end = 2 * 86_400_000L, allDay = true)
        assertEquals("P2D", Ics.durationColumn(e))
        assertEquals("P5400S", Ics.durationColumn(Ev(uid = "u", start = 0, end = 5_400_000L)))
        assertEquals("19700101T000000Z,19700102T000000Z", Ics.exdateColumn(listOf(86_400_000L, 0L, 0L)))
        assertEquals(listOf(0L, 86_400_000L), Ics.parseExdateColumn("19700101T000000Z,19700102T000000Z", "UTC"))
        assertEquals(
            listOf(1798012800000L),
            Ics.parseExdateColumn("TZID=Europe/Zurich;20261223T090000", "UTC"),
        )
    }
}
