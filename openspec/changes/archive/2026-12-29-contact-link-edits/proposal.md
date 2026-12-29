## Why
A shared list is often kept by several people: the parents of a class add the family that just arrived, or correct a number. Today a link to address books only shows them, so every change goes through the member who made it.

## What Changes
- A link to address books has an option that lets people add, change and delete contacts. It is off by default, each time a link is made, and for every existing link.
- Changes apply at once. What visitors don't see of a contact (groups, favorite, linked member, private notes) stays as it is.
- The list of links says which ones let people make changes.
- A link may have a name of its own, which visitors see at the top.

## Impact
- Specs: `contacts`.
- Data: `contact_shares.allow_edit` (0185).
- API: `POST /api/c/{token}/contacts`, `PATCH` and `DELETE /api/c/{token}/contacts/{id}`, `PUT` and `DELETE …/photo`.
- Code: `apps/contacts/shares.rs`, `packages/core/src/apps/contacts-links.ts`, `apps/homy/src/apps/contacts/{editor,links,visitor}.tsx`.
