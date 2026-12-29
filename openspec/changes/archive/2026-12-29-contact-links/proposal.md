## Why
A family often gives a list of contacts to someone who has no account: the class parents to another parent, the emergency numbers to a babysitter. Today only one contact at a time can be shared. And agents can't add to a new calendar or address book until someone finds the setting that lets them.

## What Changes
- A member makes a private link to one or several address books. Anyone holding it sees their contacts, without an account, and may save them as a `.vcf` file.
- A link may expire, ask for a password and forbid saving. Notes stay out unless the member includes them.
- Links are listed in the dialog that makes them and in Settings → Shared links, to copy again or stop. A child's link waits for a guardian.
- New calendars and address books give agents read and write access. Existing ones keep their setting.

## Impact
- Specs: `contacts`, `calendar`.
- Data: tables `contact_shares` and `contact_share_books` (0182); default of `agent_access` (0183).
- API: `/api/contact-shares` for members, `/api/c/{token}` for visitors.
- Code: `apps/contacts/shares.rs`, `packages/core/src/apps/contacts-links.ts`, `apps/homy/src/apps/contacts/{links,visitor}.tsx`.
