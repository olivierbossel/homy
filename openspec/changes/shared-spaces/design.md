## Context
Visibility is the `owner_id` column on each item table, with NULL for Family and a user id for that
member. `spaces::Viewer` turns it into SQL (`owner_id IS NULL OR owner_id = ANY(owners)`), where
`owners` is the member plus the children they supervise. About 40 modules go through it. Invoices and
subscriptions have no owner. Nothing can be shared with only some members.

## Goals
- Every item is in exactly one space: Family, a member's personal space, or a shared space of chosen
  members.
- Visibility stays one indexed predicate, computed once per request, and enforced the same way in
  routes, assistant tools, MCP, DAV and jobs.
- Existing data keeps exactly the visibility it has today.
- The client keeps working with `"mine"` and `"family"` while it learns about shared spaces.

## Non-goals
- Permissions on single items, such as sharing one document with someone outside the space it is in.
  Sharing means moving the item into a space.
- Spaces across households.

## Decisions

### Tables (0100)
```
spaces(id, household_id, kind family|personal|shared, name, owner_user_id, created_by,
       archived_at, created_at)
  unique (household_id) where kind = 'family'
  unique (household_id, owner_user_id) where kind = 'personal'
space_members(space_id, user_id, role edit|read, added_by, added_at), pk (space_id, user_id)
```
Triggers create the Family space with a household and the personal space when a member joins. Every
insert path (signup, invites, tests) gets them without code. A member who leaves keeps their personal
space, with `archived_at` set. No one sees it in lists. The household owner can delete its items or
move them to Family from Settings → Members, and will be able to export them (`member-data-portability`).

### Columns (same migration: backfill, then swap)
Each item table gets `space_id uuid NOT NULL REFERENCES spaces ON DELETE RESTRICT`, filled from
`owner_id`: NULL becomes the Family space, otherwise the personal space of `(household_id, owner_id)`.
`owner_id` is then dropped, and its indexes are rebuilt on `space_id`. `created_by` is added where
it is missing and filled from `owner_id`. Invoices and subscriptions go to Family, as they are today.
Container rows follow their container as before: events have the space of their calendar, contacts
that of their book, and transactions follow their account. The default-calendar and default-book
unique indexes become `(space_id) WHERE is_default`.

### Viewer
`Viewer { household_id, user_id, visible: Option<Vec<Uuid>>, personal: Option<Uuid>, family: Uuid }`
- `visible` lists Family, the member's personal space, the shared spaces they belong to, and the
  personal spaces of the children they supervise. `None` is the system, which sees everything.
- It is loaded once in `AuthContext` with one query.
- `Viewer::sql(col, n)` becomes `(${n}::uuid[] IS NULL OR col = ANY(${n}::uuid[]))`. Call sites only
  rename the column.
- `Scope` and `SpaceFilter` become `All | Mine | Family | Space(id)`, as a list of space ids.

Guests keep seeing Family (a babysitter needs the family calendar). Their apps are still limited, and
they can be added to shared spaces.

### Space references in the API
`SpaceRef` deserializes from `"mine"`, `"family"` or a space id. Create and move inputs take it. Items
return `space_id`. `GET /api/spaces` returns the visible spaces with their kind, name, members and
the caller's role. The client turns `space_id` into a badge and a name. Writing into a space needs the
`edit` role; a `read` member gets 403 there.

### Sharing with chosen members
`POST /api/spaces/for` with `{ members: [uuid] }`:
- The caller is always included.
- An empty set means the personal space; every household member means Family.
- Any other set returns the active shared space whose members are exactly that set, or creates it,
  named from the first names ("Anna & Léa"). The same set always gives the same space.
- Renaming never changes this.

The share dialog calls it, then moves the item.

### Moving
`spaces::move_item(db, viewer, table, id, target)`:
- The item must be visible, and the target space visible and writable.
- The caller must have created the item, or have the `edit` role in its current space.
- A child moving into any space other than their own goes through approval, as `place()` does today.
- Moving a calendar or an address book moves its events or contacts.
- Moving a file reruns storage placement: the layout folder changes, and so does encryption when
  going in or out of Family.

### Storage
- Layout folders: Family is `Family/`, a personal space is the member's folder, a shared space is
  `Shared/<name>/`.
- `encrypt_private` covers every space but Family.
- Quotas: the personal space uses the member's quota, Family the Family quota, and a shared space
  counts against the quota of the member who uploaded the file (`created_by`).

### Assistant
- Create tools get an optional `space` parameter: "me", "family" or the name of a shared space.
  Without it, the member's default space is used.
- `list_spaces` and `share_item(kind, id, space)` are new.
- The system prompt lists the member's spaces by name.

## Risks
- **Every query that used `owner_id` must change, and the SQL is in runtime strings.** Mitigations:
  `grep owner_id` must come back empty outside migrations, the whole integration suite runs, and new
  visibility tests cover each app.
- **Peer sessions edit the same tables.** Mitigations: migrations 0100–0109 are claimed, the work
  sits on its own branch (`feat/shared-spaces`), and it is rebased onto main just before merging.
