## 1. Server
- [x] 1.1 Migration `0081_carddav`: dav_name, vcard, group cards, change log and triggers
- [x] 1.2 `contacts::dav`: position, list, get_many, changes, put (cards and groups), delete; raw round trip
- [x] 1.3 `routes/dav.rs`: CardDAV paths, props, reports, MKCOL/PROPPATCH of books, gating per path
- [x] 1.4 Profiles with CalDAV and CardDAV payloads; contacts app-password and profile routes; `pnpm gen:api`

## 2. Devices
- [x] 2.1 Android: contacts sync adapter, vCard mapping, groups per book, flags on connect/status
- [x] 2.2 Core device hooks with flags; Contacts Sync dialog and offer; EN/FR strings

## 3. Tests
- [x] 3.1 Unit: raw property round trip, group cards; Kotlin vCard tests
- [x] 3.2 Integration `carddav.rs`: discovery, PUT/412, sync after app edit, groups, private book 404, gating, profile payloads
- [x] 3.3 e2e `contacts-sync.spec.ts`
