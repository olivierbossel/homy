## Why
Mail and calendars reach Homy through connected accounts, but Settings still had an "Email
addresses" section and Calendar its own "connect a CalDAV / Google / Microsoft account" forms.
Both created a connected account in the background, so a member met the same account in two or
three places, with different controls in each. There should be one place to connect, renew and
disconnect an account: Settings → Connected accounts.

## What Changes
- **BREAKING (UI)**: Settings → Email addresses is removed. Links to it (`/settings/email`,
  `?tab=email`) open Connected accounts.
- The mail of a connected account shows in its row in Connected accounts:
  - the address, its last check or pause, and its error;
  - what it picks up, editable along with the folder;
  - the messages it picked up.
- Calendar's "New calendar" offers On Homy, a subscription (`.ics` link), or **From a connected
  account**. That last one lists the member's accounts that have calendars, and links to
  Connected accounts to connect one. The calendar sheet sends "Sign in again" and managing the
  account to Connected accounts too.
- **BREAKING (API)**: removed routes:
  - `POST /api/mailboxes` (add an address);
  - `DELETE /api/mailboxes/{id}`;
  - `POST /api/mailboxes/{id}/check`;
  - `POST /api/mailboxes/oauth/{provider}`;
  - `GET|PUT|DELETE /api/instance/mail-sign-in[/{provider}]`;
  - `POST /api/calendar/accounts/caldav`.

  These routes stay:
  - `GET /api/mailboxes`, without `sign_in`;
  - `PATCH /api/mailboxes/{id}` (monitors, folder, pause);
  - `GET /api/mailboxes/{id}/messages`.

  Calendar accounts stay readable and syncable. `DELETE /api/calendar/accounts/{id}` stays for
  `.ics` subscriptions.
- Meeting sign-in (Zoom, Teams) is unchanged.

## Impact
- Server:
  - `routes/mailboxes.rs`;
  - `homy-core/src/mailboxes` (`create`, `delete`, `check_now`, `oauth.rs` removed);
  - `routes/apps/calendar.rs` and `apps/calendar/providers` (`connect_caldav` removed).
- Client:
  - `settings-email.tsx` and `connected-accounts-hint.tsx` are removed;
  - new `components/mailbox.tsx`;
  - `settings-connections.tsx`, `apps/calendar/{external,calendars}.tsx`;
  - `packages/core` settings sections, mailbox hooks and strings.
- Tests:
  - integration: mailboxes, bank email, connections, calendar external;
  - e2e: mailboxes, money bank email, calendar external, settings.
