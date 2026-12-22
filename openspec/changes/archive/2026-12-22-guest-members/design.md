## Decisions
- **Guest is a profile, not a role.** Roles say what a member manages; profiles say what they see. A guest
  is always a `member`. `AccessRow::apps()` intersects the effective apps with Calendar and Shopping, so
  turning apps back on in the sheet can't widen a guest.
- **Expiry is checked on every request**, in `into_context`, so sessions, API tokens and chat channels all
  stop at once. The date is inclusive (they still have their last day).
- **Inbox** routes carry a `NoGuests` marker checked by the `Auth` extractor (403), like `AppId` gates apps.
  Channel uploads fail on the guest's 0-byte quota.
- **Approval keeps the item in the child's space** with `family_requested_at` set, instead of a new state
  or table: visibility, quotas and moves keep working, guardians already see a child's items, and
  approving is just "move to Family". `spaces::place` decides owner and waiting for every upload path
  (documents, photos, Inbox filing) and `move_owner` for moves. A guardian moving a child's item shares it
  directly.
- **Who approves**: owner and admins, for the children they supervise (`ctx.supervised`), in apps they have.
- Existing children get approval on in the migration, matching the new child defaults.
