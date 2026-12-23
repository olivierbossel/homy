package ch.homy.calendar

import android.accounts.Account
import android.content.ContentProviderClient
import android.content.ContentProviderOperation
import android.content.ContentUris
import android.content.ContentValues
import android.content.SyncResult
import android.net.Uri
import android.provider.ContactsContract
import android.provider.ContactsContract.CommonDataKinds.Email
import android.provider.ContactsContract.CommonDataKinds.Event
import android.provider.ContactsContract.CommonDataKinds.GroupMembership
import android.provider.ContactsContract.CommonDataKinds.Nickname
import android.provider.ContactsContract.CommonDataKinds.Note
import android.provider.ContactsContract.CommonDataKinds.Organization
import android.provider.ContactsContract.CommonDataKinds.Phone
import android.provider.ContactsContract.CommonDataKinds.Photo
import android.provider.ContactsContract.CommonDataKinds.Relation
import android.provider.ContactsContract.CommonDataKinds.StructuredName
import android.provider.ContactsContract.CommonDataKinds.StructuredPostal
import android.provider.ContactsContract.CommonDataKinds.Website
import android.provider.ContactsContract.Data
import android.provider.ContactsContract.Groups
import android.provider.ContactsContract.RawContacts
import android.util.Log
import java.io.IOException
import java.util.UUID

/**
 * One contacts sync of the Homy account: address books (one group each), then what changed on
 * the phone goes up, then what changed on the server comes down. The server wins conflicts.
 *
 * Local rows: a group's `SOURCE_ID` is its book href and `SYNC1` its sync token. A raw contact's
 * `SOURCE_ID` is its card name, `SYNC1` its ETag, `SYNC2` its book href, and `SYNC4` the server's
 * card without photo, so what Android doesn't map survives an edit on the phone.
 */
class ContactsSync(
    private val account: Account,
    private val provider: ContentProviderClient,
    private val dav: DavClient,
    private val result: SyncResult,
) {
    private fun Uri.asSyncAdapter(): Uri = buildUpon()
        .appendQueryParameter(ContactsContract.CALLER_IS_SYNCADAPTER, "true")
        .appendQueryParameter(RawContacts.ACCOUNT_NAME, account.name)
        .appendQueryParameter(RawContacts.ACCOUNT_TYPE, account.type)
        .build()

    private val groupsUri = Groups.CONTENT_URI.asSyncAdapter()
    private val rawUri = RawContacts.CONTENT_URI.asSyncAdapter()
    private val dataUri = Data.CONTENT_URI.asSyncAdapter()
    private val mine = "${RawContacts.ACCOUNT_NAME} = ? AND ${RawContacts.ACCOUNT_TYPE} = ?"
    private val mineArgs = arrayOf(account.name, account.type)

    private class LocalGroup(val id: Long, val href: String, val token: String?)

    fun run() {
        showUngrouped()
        val remote = dav.addressBooks()
        val local = localGroups()
        for (g in local.values) {
            if (remote.none { it.href == g.href }) {
                provider.delete(rawUri, "$mine AND ${RawContacts.SYNC2} = ?", mineArgs + g.href)
                provider.delete(ContentUris.withAppendedId(groupsUri, g.id), null, null)
                result.stats.numDeletes++
            }
        }
        val groups = remote.associate { it.href to upsertGroup(it, local[it.href]?.id) }
        assignNew(remote, groups)
        for (r in remote) {
            val gid = groups.getValue(r.href)
            try {
                if (r.writable) upload(r.href)
                download(r.href, gid, local[r.href]?.token)
            } catch (e: AuthException) {
                throw e
            } catch (e: IOException) {
                Log.w(TAG, "sync of ${r.href} failed", e)
                result.stats.numIoExceptions++
            }
        }
    }

    // ---------------------------------------------------------------- groups

    /** Contacts of the account show even outside a group. */
    private fun showUngrouped() {
        val v = ContentValues().apply {
            put(ContactsContract.Settings.ACCOUNT_NAME, account.name)
            put(ContactsContract.Settings.ACCOUNT_TYPE, account.type)
            put(ContactsContract.Settings.UNGROUPED_VISIBLE, 1)
            put(ContactsContract.Settings.SHOULD_SYNC, 1)
        }
        runCatching { provider.insert(ContactsContract.Settings.CONTENT_URI.asSyncAdapter(), v) }
    }

    private fun localGroups(): Map<String, LocalGroup> {
        val out = HashMap<String, LocalGroup>()
        provider.query(
            groupsUri, arrayOf(Groups._ID, Groups.SOURCE_ID, Groups.SYNC1),
            "${Groups.ACCOUNT_NAME} = ? AND ${Groups.ACCOUNT_TYPE} = ?", mineArgs, null,
        )?.use { c ->
            while (c.moveToNext()) {
                val href = c.getString(1) ?: continue
                out[href] = LocalGroup(c.getLong(0), href, c.getString(2))
            }
        }
        return out
    }

    private fun upsertGroup(r: RemoteBook, id: Long?): Long {
        val v = ContentValues().apply {
            put(Groups.TITLE, r.name)
            put(Groups.GROUP_VISIBLE, 1)
            put(Groups.SHOULD_SYNC, 1)
            put(Groups.GROUP_IS_READ_ONLY, if (r.writable) 0 else 1)
        }
        if (id != null) {
            provider.update(ContentUris.withAppendedId(groupsUri, id), v, null, null)
            return id
        }
        v.put(Groups.ACCOUNT_NAME, account.name)
        v.put(Groups.ACCOUNT_TYPE, account.type)
        v.put(Groups.SOURCE_ID, r.href)
        val uri = provider.insert(groupsUri, v) ?: throw IOException("could not add group")
        return ContentUris.parseId(uri)
    }

    private fun saveToken(groupId: Long, token: String?) {
        val v = ContentValues().apply { put(Groups.SYNC1, token) }
        provider.update(ContentUris.withAppendedId(groupsUri, groupId), v, null, null)
    }

    /** Contacts made on the phone go to the book of their group, else the first writable one. */
    private fun assignNew(remote: List<RemoteBook>, groups: Map<String, Long>) {
        val fallback = remote.firstOrNull { it.writable }?.href ?: return
        val byGroup = groups.entries.associate { (href, id) -> id to href }
        val fresh = ArrayList<Long>()
        provider.query(rawUri, arrayOf(RawContacts._ID), "$mine AND ${RawContacts.SYNC2} IS NULL", mineArgs, null)
            ?.use { c -> while (c.moveToNext()) fresh.add(c.getLong(0)) }
        for (id in fresh) {
            var href: String? = null
            provider.query(
                dataUri, arrayOf(GroupMembership.GROUP_ROW_ID),
                "${Data.RAW_CONTACT_ID} = ? AND ${Data.MIMETYPE} = ?",
                arrayOf("$id", GroupMembership.CONTENT_ITEM_TYPE), null,
            )?.use { c ->
                while (c.moveToNext() && href == null) {
                    href = byGroup[c.getLong(0)]?.takeIf { h -> remote.any { it.href == h && it.writable } }
                }
            }
            val v = ContentValues().apply { put(RawContacts.SYNC2, href ?: fallback) }
            provider.update(ContentUris.withAppendedId(rawUri, id), v, null, null)
        }
    }

    // ---------------------------------------------------------------- local contacts

    private class Raw(val id: Long, val name: String?, val etag: String?, val base: String?, val dirty: Boolean, val deleted: Boolean)

    private fun raws(where: String, args: Array<String>): List<Raw> {
        val out = ArrayList<Raw>()
        provider.query(
            rawUri,
            arrayOf(RawContacts._ID, RawContacts.SOURCE_ID, RawContacts.SYNC1, RawContacts.SYNC4, RawContacts.DIRTY, RawContacts.DELETED),
            "$mine AND $where", mineArgs + args, null,
        )?.use { c ->
            while (c.moveToNext()) {
                out.add(
                    Raw(
                        c.getLong(0), c.getString(1), c.getString(2), c.getString(3),
                        c.getInt(4) == 1, c.getInt(5) == 1,
                    ),
                )
            }
        }
        return out
    }

    /** The phone's fields of a raw contact, as a card. */
    private fun read(rawId: Long): Card {
        var card = Card()
        val phones = ArrayList<Item>()
        val emails = ArrayList<Item>()
        val urls = ArrayList<Item>()
        val addresses = ArrayList<PostalAddress>()
        val dates = ArrayList<Item>()
        val related = ArrayList<Item>()
        val cols = arrayOf(Data.MIMETYPE) + (1..15).map { "data$it" }
        provider.query(dataUri, cols, "${Data.RAW_CONTACT_ID} = ?", arrayOf("$rawId"), null)?.use { c ->
            while (c.moveToNext()) {
                fun s(i: Int): String = if (c.isNull(i)) "" else c.getString(i)
                fun type(i: Int): Int = if (c.isNull(i)) 0 else c.getInt(i)
                when (c.getString(0)) {
                    StructuredName.CONTENT_ITEM_TYPE -> card = card.copy(
                        name = s(1), given = s(2), family = s(3), prefix = s(4), middle = s(5), suffix = s(6),
                        phoneticGiven = s(7), phoneticFamily = s(9),
                    )
                    Nickname.CONTENT_ITEM_TYPE -> card = card.copy(nickname = s(1))
                    Organization.CONTENT_ITEM_TYPE -> card = card.copy(organization = s(1), title = s(4), department = s(5))
                    Phone.CONTENT_ITEM_TYPE -> phones.add(Item(phoneLabel(type(2), s(3)), s(1)))
                    Email.CONTENT_ITEM_TYPE -> emails.add(Item(emailLabel(type(2), s(3)), s(1)))
                    Website.CONTENT_ITEM_TYPE -> urls.add(Item(websiteLabel(type(2), s(3)), s(1)))
                    StructuredPostal.CONTENT_ITEM_TYPE -> addresses.add(
                        PostalAddress(postalLabel(type(2), s(3)), s(4), s(7), s(8), s(9), s(10)),
                    )
                    Event.CONTENT_ITEM_TYPE -> {
                        val d = Vcard.date(s(1)) ?: continue
                        when (type(2)) {
                            Event.TYPE_BIRTHDAY -> card = card.copy(birthday = d)
                            Event.TYPE_ANNIVERSARY -> dates.add(Item("anniversary", d))
                            Event.TYPE_CUSTOM -> dates.add(Item(s(3), d))
                            else -> dates.add(Item("other", d))
                        }
                    }
                    Relation.CONTENT_ITEM_TYPE -> related.add(Item(relationLabel(type(2), s(3)), s(1)))
                    Note.CONTENT_ITEM_TYPE -> card = card.copy(note = s(1))
                }
            }
        }
        return card.copy(
            phones = phones, emails = emails, urls = urls, addresses = addresses, dates = dates,
            related = related, photo = photoOf(rawId),
        )
    }

    /** The full-size photo, else the thumbnail. */
    private fun photoOf(rawId: Long): ByteArray? {
        val display = Uri.withAppendedPath(
            ContentUris.withAppendedId(RawContacts.CONTENT_URI, rawId), RawContacts.DisplayPhoto.CONTENT_DIRECTORY,
        )
        runCatching {
            provider.openAssetFile(display, "r")?.use { f -> f.createInputStream().use { return it.readBytes() } }
        }
        provider.query(
            dataUri, arrayOf(Photo.PHOTO), "${Data.RAW_CONTACT_ID} = ? AND ${Data.MIMETYPE} = ?",
            arrayOf("$rawId", Photo.CONTENT_ITEM_TYPE), null,
        )?.use { c -> if (c.moveToNext() && !c.isNull(0)) return c.getBlob(0) }
        return null
    }

    // ---------------------------------------------------------------- upload

    private fun href(book: String, name: String) = book.trimEnd('/') + "/" + Uri.encode(name)

    private fun upload(book: String) {
        for (r in raws("${RawContacts.SYNC2} = ? AND ${RawContacts.DELETED} = 1", arrayOf(book))) {
            if (r.name != null) {
                try {
                    dav.delete(href(book, r.name), r.etag)
                } catch (_: PreconditionException) {
                    // Changed on the server meanwhile: it comes back with the download.
                } catch (_: ForbiddenException) {
                }
            }
            provider.delete(ContentUris.withAppendedId(rawUri, r.id), null, null)
            result.stats.numDeletes++
        }
        for (r in raws("${RawContacts.SYNC2} = ? AND ${RawContacts.DIRTY} = 1 AND ${RawContacts.DELETED} = 0", arrayOf(book))) {
            val card = read(r.id)
            val name = r.name ?: "${UUID.randomUUID()}.vcf"
            val text = Vcard.write(card.copy(uid = r.name?.let { "" } ?: name.removeSuffix(".vcf")), r.base)
            try {
                val etag = dav.putCard(href(book, name), text, r.name?.let { r.etag })
                val v = ContentValues().apply {
                    put(RawContacts.SOURCE_ID, name)
                    put(RawContacts.SYNC1, etag)
                    put(RawContacts.SYNC4, Vcard.withoutPhoto(text))
                    put(RawContacts.DIRTY, 0)
                }
                provider.update(ContentUris.withAppendedId(rawUri, r.id), v, null, null)
                result.stats.numUpdates++
            } catch (_: PreconditionException) {
                forget(r.id)
            } catch (_: ForbiddenException) {
                forget(r.id)
            }
        }
    }

    /** The server's copy wins: drop the ETag so the download replaces the contact. */
    private fun forget(rawId: Long) {
        val v = ContentValues().apply {
            putNull(RawContacts.SYNC1)
            put(RawContacts.DIRTY, 0)
        }
        provider.update(ContentUris.withAppendedId(rawUri, rawId), v, null, null)
    }

    // ---------------------------------------------------------------- download

    private fun download(book: String, groupId: Long, token: String?) {
        var full = token == null
        val changes = try {
            dav.changes(book, token)
        } catch (_: TokenGoneException) {
            full = true
            dav.changes(book, null)
        }
        val known = HashMap<String, Raw>()
        for (r in raws("${RawContacts.SYNC2} = ? AND ${RawContacts.SOURCE_ID} IS NOT NULL", arrayOf(book))) {
            known[r.name!!] = r
        }
        for (h in changes.deleted) {
            known[Dav.name(h)]?.let {
                provider.delete(ContentUris.withAppendedId(rawUri, it.id), null, null)
                result.stats.numDeletes++
            }
        }
        val wanted = changes.changed.filter { c ->
            val r = known[Dav.name(c.href)]
            r == null || (r.etag != c.etag && !r.dirty)
        }
        for (f in dav.fetchCards(book, wanted.map { it.href })) {
            apply(book, groupId, Dav.name(f.href), f.etag, f.data, known[Dav.name(f.href)])
        }
        if (full) {
            val present = changes.changed.map { Dav.name(it.href) }.toSet()
            for ((name, r) in known) {
                if (name !in present && !r.dirty) provider.delete(ContentUris.withAppendedId(rawUri, r.id), null, null)
            }
        }
        saveToken(groupId, changes.token)
    }

    /** Replace a raw contact's rows with the server's card. */
    private fun apply(book: String, groupId: Long, name: String, etag: String?, text: String, existing: Raw?) {
        val card = Vcard.parse(text)
        // Apple group cards are not people: the books are the phone's groups.
        if (card.group) return
        val ops = ArrayList<ContentProviderOperation>()
        val raw = ContentValues().apply {
            put(RawContacts.SOURCE_ID, name)
            put(RawContacts.SYNC1, etag)
            put(RawContacts.SYNC2, book)
            put(RawContacts.SYNC4, Vcard.withoutPhoto(text))
            put(RawContacts.DIRTY, 0)
        }
        val back: Int?
        if (existing != null) {
            ops.add(ContentProviderOperation.newUpdate(ContentUris.withAppendedId(rawUri, existing.id)).withValues(raw).build())
            ops.add(
                ContentProviderOperation.newDelete(dataUri)
                    .withSelection("${Data.RAW_CONTACT_ID} = ?", arrayOf("${existing.id}")).build(),
            )
            back = null
        } else {
            raw.put(RawContacts.ACCOUNT_NAME, account.name)
            raw.put(RawContacts.ACCOUNT_TYPE, account.type)
            ops.add(ContentProviderOperation.newInsert(rawUri).withValues(raw).build())
            back = 0
        }
        fun row(mime: String, values: ContentValues) {
            val b = ContentProviderOperation.newInsert(dataUri).withValues(values).withValue(Data.MIMETYPE, mime)
            if (back != null) b.withValueBackReference(Data.RAW_CONTACT_ID, back)
            else b.withValue(Data.RAW_CONTACT_ID, existing!!.id)
            ops.add(b.build())
        }
        fun cv(vararg pairs: Pair<String, Any?>) = ContentValues().apply {
            for ((k, v) in pairs) when (v) {
                null -> putNull(k)
                is Int -> put(k, v)
                is Long -> put(k, v)
                is ByteArray -> put(k, v)
                else -> put(k, v.toString())
            }
        }
        row(
            StructuredName.CONTENT_ITEM_TYPE,
            cv(
                StructuredName.DISPLAY_NAME to card.name, StructuredName.GIVEN_NAME to card.given,
                StructuredName.FAMILY_NAME to card.family, StructuredName.PREFIX to card.prefix,
                StructuredName.MIDDLE_NAME to card.middle, StructuredName.SUFFIX to card.suffix,
                StructuredName.PHONETIC_GIVEN_NAME to card.phoneticGiven,
                StructuredName.PHONETIC_FAMILY_NAME to card.phoneticFamily,
            ),
        )
        if (card.nickname.isNotBlank()) row(Nickname.CONTENT_ITEM_TYPE, cv(Nickname.NAME to card.nickname))
        if (card.organization.isNotBlank() || card.title.isNotBlank() || card.department.isNotBlank()) {
            row(
                Organization.CONTENT_ITEM_TYPE,
                cv(
                    Organization.COMPANY to card.organization, Organization.TITLE to card.title,
                    Organization.DEPARTMENT to card.department, Organization.TYPE to Organization.TYPE_WORK,
                ),
            )
        }
        for (p in card.phones) {
            val (t, l) = phoneType(p.label)
            row(Phone.CONTENT_ITEM_TYPE, cv(Phone.NUMBER to p.value, Phone.TYPE to t, Phone.LABEL to l))
        }
        for (e in card.emails) {
            val (t, l) = placeType(e.label, Email.TYPE_HOME, Email.TYPE_WORK, Email.TYPE_OTHER, Email.TYPE_CUSTOM)
            row(Email.CONTENT_ITEM_TYPE, cv(Email.ADDRESS to e.value, Email.TYPE to t, Email.LABEL to l))
        }
        for (u in card.urls) {
            val (t, l) = if (u.label == "homepage") Website.TYPE_HOMEPAGE to null
            else placeType(u.label, Website.TYPE_HOME, Website.TYPE_WORK, Website.TYPE_OTHER, Website.TYPE_CUSTOM)
            row(Website.CONTENT_ITEM_TYPE, cv(Website.URL to u.value, Website.TYPE to t, Website.LABEL to l))
        }
        for (a in card.addresses) {
            val (t, l) = placeType(a.label, StructuredPostal.TYPE_HOME, StructuredPostal.TYPE_WORK, StructuredPostal.TYPE_OTHER, StructuredPostal.TYPE_CUSTOM)
            row(
                StructuredPostal.CONTENT_ITEM_TYPE,
                cv(
                    StructuredPostal.STREET to a.street, StructuredPostal.CITY to a.city,
                    StructuredPostal.REGION to a.region, StructuredPostal.POSTCODE to a.postcode,
                    StructuredPostal.COUNTRY to a.country, StructuredPostal.TYPE to t, StructuredPostal.LABEL to l,
                ),
            )
        }
        card.birthday?.let { row(Event.CONTENT_ITEM_TYPE, cv(Event.START_DATE to it, Event.TYPE to Event.TYPE_BIRTHDAY)) }
        for (d in card.dates) {
            val (t, l) = when (d.label) {
                "anniversary" -> Event.TYPE_ANNIVERSARY to null
                "", "other" -> Event.TYPE_OTHER to null
                else -> Event.TYPE_CUSTOM to d.label
            }
            row(Event.CONTENT_ITEM_TYPE, cv(Event.START_DATE to d.value, Event.TYPE to t, Event.LABEL to l))
        }
        for (r in card.related) {
            val t = RELATIONS[r.label]
            row(
                Relation.CONTENT_ITEM_TYPE,
                cv(Relation.NAME to r.value, Relation.TYPE to (t ?: Relation.TYPE_CUSTOM), Relation.LABEL to (if (t == null) r.label else null)),
            )
        }
        if (card.note.isNotBlank()) row(Note.CONTENT_ITEM_TYPE, cv(Note.NOTE to card.note))
        card.photo?.let { row(Photo.CONTENT_ITEM_TYPE, cv(Photo.PHOTO to it)) }
        row(GroupMembership.CONTENT_ITEM_TYPE, cv(GroupMembership.GROUP_ROW_ID to groupId))
        provider.applyBatch(ops)
        if (existing != null) result.stats.numUpdates++ else result.stats.numInserts++
    }

    // ---------------------------------------------------------------- labels

    private fun phoneLabel(type: Int, label: String): String = when (type) {
        Phone.TYPE_MOBILE -> "mobile"
        Phone.TYPE_HOME -> "home"
        Phone.TYPE_WORK -> "work"
        Phone.TYPE_MAIN -> "main"
        Phone.TYPE_PAGER -> "pager"
        Phone.TYPE_FAX_HOME -> "home fax"
        Phone.TYPE_FAX_WORK -> "work fax"
        Phone.TYPE_OTHER_FAX -> "fax"
        Phone.TYPE_CUSTOM -> if (label.equals("iphone", true)) "iphone" else label
        else -> "other"
    }

    private fun phoneType(label: String): Pair<Int, String?> = when (label) {
        "mobile" -> Phone.TYPE_MOBILE to null
        "iphone" -> Phone.TYPE_CUSTOM to "iPhone"
        "home" -> Phone.TYPE_HOME to null
        "work" -> Phone.TYPE_WORK to null
        "main" -> Phone.TYPE_MAIN to null
        "pager" -> Phone.TYPE_PAGER to null
        "home fax" -> Phone.TYPE_FAX_HOME to null
        "work fax" -> Phone.TYPE_FAX_WORK to null
        "fax" -> Phone.TYPE_OTHER_FAX to null
        "", "other" -> Phone.TYPE_OTHER to null
        else -> Phone.TYPE_CUSTOM to label
    }

    private fun place(type: Int, label: String, home: Int, work: Int, custom: Int): String = when (type) {
        home -> "home"
        work -> "work"
        custom -> label
        else -> "other"
    }

    private fun emailLabel(type: Int, label: String) = place(type, label, Email.TYPE_HOME, Email.TYPE_WORK, Email.TYPE_CUSTOM)
    private fun postalLabel(type: Int, label: String) =
        place(type, label, StructuredPostal.TYPE_HOME, StructuredPostal.TYPE_WORK, StructuredPostal.TYPE_CUSTOM)
    private fun websiteLabel(type: Int, label: String) =
        if (type == Website.TYPE_HOMEPAGE) "homepage" else place(type, label, Website.TYPE_HOME, Website.TYPE_WORK, Website.TYPE_CUSTOM)

    private fun placeType(label: String, home: Int, work: Int, other: Int, custom: Int): Pair<Int, String?> = when (label) {
        "home" -> home to null
        "work" -> work to null
        "", "other" -> other to null
        else -> custom to label
    }

    private fun relationLabel(type: Int, label: String): String =
        if (type == Relation.TYPE_CUSTOM) label else RELATIONS.entries.firstOrNull { it.value == type }?.key ?: ""

    companion object {
        const val TAG = "HomyContacts"
        private val RELATIONS = mapOf(
            "spouse" to Relation.TYPE_SPOUSE, "partner" to Relation.TYPE_PARTNER, "child" to Relation.TYPE_CHILD,
            "mother" to Relation.TYPE_MOTHER, "father" to Relation.TYPE_FATHER, "parent" to Relation.TYPE_PARENT,
            "brother" to Relation.TYPE_BROTHER, "sister" to Relation.TYPE_SISTER, "friend" to Relation.TYPE_FRIEND,
            "assistant" to Relation.TYPE_ASSISTANT, "manager" to Relation.TYPE_MANAGER,
        )
    }
}
