## Decisions
- **Admins are users, not a household role.** `users.is_admin` is separate from owner/admin in a
  household. The installation always keeps at least one admin.
- **Sizes, not content.** The admin lists come from counts and sums (`files.size_bytes`); no route
  returns a household's items.
- **Signup setting.** `instance_settings.signup` is NULL until an admin sets it, and NULL follows
  `HOMY_ALLOW_SIGNUP`, so existing installs behave as before. The first account can always register.
- **`AdminAuth`.** Built on `SignedIn`, so an admin in no household can still open `/admin`.
- **E2E.** The admin spec runs in its own Playwright project after the others, serially, and puts
  the settings back; a global setup reopens signup in case a run stopped half-way.
