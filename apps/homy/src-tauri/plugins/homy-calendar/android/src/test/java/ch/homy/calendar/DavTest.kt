package ch.homy.calendar

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class DavTest {
    @Test
    fun calendarsWithColorAndPrivileges() {
        val xml = """<?xml version="1.0" encoding="utf-8"?>
<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:ic="http://apple.com/ns/ical/">
 <d:response><d:href>/dav/calendars/</d:href>
  <d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
 </d:response>
 <d:response><d:href>/dav/calendars/a/</d:href>
  <d:propstat><d:prop><d:resourcetype><d:collection/><c:calendar/></d:resourcetype><d:displayname>Family &amp; friends</d:displayname>
   <ic:calendar-color>#7C3AEDFF</ic:calendar-color>
   <d:current-user-privilege-set><d:privilege><d:read/></d:privilege></d:current-user-privilege-set></d:prop>
   <d:status>HTTP/1.1 200 OK</d:status></d:propstat>
 </d:response>
 <d:response><d:href>/dav/calendars/b/</d:href>
  <d:propstat><d:prop><d:resourcetype><d:collection/><c:calendar/></d:resourcetype><d:displayname>Mine</d:displayname>
   <d:current-user-privilege-set><d:privilege><d:read/></d:privilege><d:privilege><d:write-content/></d:privilege></d:current-user-privilege-set></d:prop>
   <d:status>HTTP/1.1 200 OK</d:status></d:propstat>
  <d:propstat><d:prop><ic:calendar-color/></d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat>
 </d:response>
</d:multistatus>"""
        val cals = Dav.parseCalendars(xml)
        assertEquals(listOf("/dav/calendars/a/", "/dav/calendars/b/"), cals.map { it.href })
        assertEquals("Family & friends", cals[0].name)
        assertEquals(0xFF7C3AED.toInt(), cals[0].color)
        assertFalse(cals[0].writable)
        assertTrue(cals[1].writable)
        assertEquals(null, cals[1].color)
    }

    @Test
    fun changesAndMultiget() {
        val sync = """<d:multistatus xmlns:d="DAV:">
 <d:response><d:href>/dav/calendars/a/x.ics</d:href><d:propstat><d:prop><d:getetag>"12"</d:getetag></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>
 <d:response><d:href>/dav/calendars/a/gone%20one.ics</d:href><d:status>HTTP/1.1 404 Not Found</d:status></d:response>
 <d:sync-token>http://homy.app/ns/sync/12</d:sync-token>
</d:multistatus>"""
        val c = Dav.parseChanges(sync)
        assertEquals(listOf(Etagged("/dav/calendars/a/x.ics", "\"12\"")), c.changed)
        assertEquals(listOf("/dav/calendars/a/gone%20one.ics"), c.deleted)
        assertEquals("http://homy.app/ns/sync/12", c.token)
        assertEquals("gone one.ics", Dav.name(c.deleted[0]))

        val mg = """<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
 <d:response><d:href>/dav/calendars/a/x.ics</d:href><d:propstat><d:prop><d:getetag>"12"</d:getetag>
 <c:calendar-data>BEGIN:VCALENDAR&#13;
END:VCALENDAR</c:calendar-data></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>
</d:multistatus>"""
        val f = Dav.parseMultiget(mg)
        assertEquals(1, f.size)
        assertTrue(f[0].data.startsWith("BEGIN:VCALENDAR"))
        assertTrue(Dav.multiget(listOf("/a&b.ics")).contains("<d:href>/a&amp;b.ics</d:href>"))
    }
}
