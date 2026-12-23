package ch.homy.calendar

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class VcardTest {
    private val server = "BEGIN:VCARD\r\nVERSION:3.0\r\nPRODID:-//Homy//Contacts//EN\r\nUID:abc@homy\r\n" +
        "FN:Dr Anne Favre\r\nN:Favre;Anne;;Dr;\r\nORG:Cabinet;Dentaire\r\nTITLE:Dentiste\r\n" +
        "TEL;TYPE=CELL,pref:+41 79 123 45 67\r\nTEL;TYPE=HOME,FAX:+41 21 000\r\n" +
        "item1.TEL:+41 22 111\r\nitem1.X-ABLabel:Chalet\r\n" +
        "EMAIL;TYPE=INTERNET,WORK:anne@favre.ch\r\nADR;TYPE=HOME:;;Av. de la Gare 1;Lausanne;VD;1003;Suisse\r\n" +
        "item2.URL:https://favre.ch\r\nitem2.X-ABLabel:_\$!<HomePage>!\$_\r\nBDAY:--0602\r\n" +
        "item3.X-ABDATE:2001-09-15\r\nitem3.X-ABLabel:_\$!<Anniversary>!\$_\r\n" +
        "item4.X-ABRELATEDNAMES:Paul\r\nitem4.X-ABLabel:_\$!<Spouse>!\$_\r\n" +
        "NOTE:Contrôle\\, chaque année\\nApporter carte\r\nCATEGORIES:santé\r\nX-CUSTOM:1\r\n" +
        "item9.X-SOMETHING:kept\r\nPHOTO;ENCODING=b;TYPE=JPEG:AAEC\r\nEND:VCARD\r\n"

    @Test
    fun readsServerCards() {
        val c = Vcard.parse(server)
        assertEquals("abc@homy", c.uid)
        assertEquals("Anne", c.given)
        assertEquals("Dr", c.prefix)
        assertEquals("Cabinet", c.organization)
        assertEquals("Dentaire", c.department)
        assertEquals(
            listOf(Item("mobile", "+41 79 123 45 67"), Item("home fax", "+41 21 000"), Item("Chalet", "+41 22 111")),
            c.phones,
        )
        assertEquals(listOf(Item("work", "anne@favre.ch")), c.emails)
        assertEquals(PostalAddress("home", "Av. de la Gare 1", "Lausanne", "VD", "1003", "Suisse"), c.addresses[0])
        assertEquals(listOf(Item("homepage", "https://favre.ch")), c.urls)
        assertEquals("--06-02", c.birthday)
        assertEquals(listOf(Item("anniversary", "2001-09-15")), c.dates)
        assertEquals(listOf(Item("spouse", "Paul")), c.related)
        assertEquals("Contrôle, chaque année\nApporter carte", c.note)
        assertArrayEquals(byteArrayOf(0, 1, 2), c.photo)
        assertFalse(c.group)
    }

    @Test
    fun writesKeepingWhatAndroidDoesNotMap() {
        val edited = Vcard.parse(server).copy(phones = listOf(Item("work", "+41 21 999")), photo = null)
        val out = Vcard.write(edited, Vcard.withoutPhoto(server))
        assertTrue(out.contains("UID:abc@homy\r\n"))
        assertTrue(out.contains("TEL;TYPE=WORK:+41 21 999\r\n"))
        assertFalse(out.contains("+41 79 123"))
        // Unmanaged lines survive, managed ones are not doubled.
        assertTrue(out.contains("CATEGORIES:santé\r\n"))
        assertTrue(out.contains("X-CUSTOM:1\r\n"))
        assertTrue(out.contains("item9.X-SOMETHING:kept\r\n"))
        assertEquals(1, Regex("BDAY").findAll(out).count())
        assertFalse(out.contains("PHOTO"))
        // And it reads back the same.
        val back = Vcard.parse(out)
        assertEquals(edited.copy(uid = "abc@homy"), back.copy(photo = null))
    }

    @Test
    fun customLabelsAndPhotosRoundTrip() {
        val c = Card(
            uid = "x", given = "Léa", family = "Morel",
            phones = listOf(Item("Chalet", "+41 1"), Item("iphone", "+41 2"), Item("", "+41 3")),
            related = listOf(Item("Coach", "Marc")),
            dates = listOf(Item("", "--12-24")),
            photo = ByteArray(300) { it.toByte() },
        )
        val back = Vcard.parse(Vcard.write(c, null))
        assertEquals(c.phones, back.phones)
        assertEquals(c.related, back.related)
        assertEquals(c.dates, back.dates)
        assertEquals("Léa Morel", back.name)
        assertArrayEquals(c.photo, back.photo)
    }

    @Test
    fun groupsAndDates() {
        val g = Vcard.parse("BEGIN:VCARD\nVERSION:3.0\nFN:School\nX-ADDRESSBOOKSERVER-KIND:group\nX-ADDRESSBOOKSERVER-MEMBER:urn:uuid:a\nEND:VCARD\n")
        assertTrue(g.group)
        assertEquals("--03-14", Vcard.date("--0314"))
        assertEquals("--03-14", Vcard.date("1604-03-14"))
        assertEquals("1975-06-02", Vcard.date("19750602T000000Z"))
        assertEquals(null, Vcard.date("soon"))
        assertEquals("AQID", Base64.encode(byteArrayOf(1, 2, 3)))
        assertArrayEquals(byteArrayOf(1, 2, 3, 4), Base64.decode("AQIDBA=="))
    }
}
