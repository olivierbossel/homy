## Why
Members connect the same Google or Microsoft account twice today: once in Settings → Email for
mail monitors and once in Calendar for external calendars. Each place has its own sign-in, its
own tokens and its own admin setup. Members of providers without OAuth (iCloud, Fastmail,
Infomaniak…) have to know the server names. Assistant mail tools and contacts sync come next,
and they need one place where a member's accounts live.

## What Changes
- New core **Connected accounts** (Settings → Connected accounts). A member signs in once per
  account and picks its services (mail, calendar). The account then feeds mail monitors and
  calendar sync.
- Three ways to connect:
  - Google and Microsoft by OAuth (one sign-in, only the scopes of the chosen services);
  - presets with an app password and the servers filled in (iCloud, Fastmail, Yahoo, Infomaniak,
    GMX, Zoho), plus Nextcloud, which creates the app password itself;
  - "Other server" (IMAP, CalDAV, and CardDAV later).
- When adding an account, the member chooses what the assistant may do with its mail (none,
  read, draft, send). The tools come with `assistant-mail`.
- Admins choose which providers and services members see, and set the Google and Microsoft
  OAuth clients in one panel, Connected services. This replaces Mail sign-in.
- Existing mail addresses and calendar accounts become connected accounts at startup. The
  mail and calendar sign-in endpoints still work and go through the new flow.

## Non-goals
- Contacts sync (`contacts-external-sync`) and assistant mail tools (`assistant-mail`).
- Shared household accounts: an account is its member's only.
- Zoom (meeting links) and `.ics` subscriptions stay in Calendar.

## Impact
- Migration `0090_connections`.
- `homy-core::connections`: catalog, OAuth, tokens, checks.
- `mailboxes` and `calendar::providers` use connections.
- Routes `/connections/*` and `/instance/connections/*`.
- App: Settings → Connected accounts, the connect dialog, and the Connected services admin
  panel. Email and Calendar open the same dialog.
