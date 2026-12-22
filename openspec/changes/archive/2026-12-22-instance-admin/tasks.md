## 1. Server
- [x] 1.1 Migration `0024_instance.sql` (`users.is_admin`, `instance_settings`)
- [x] 1.2 `instance.rs`: settings, `can_create`, admins, households and users overview, `set_admin`
- [x] 1.3 Registration follows the signup setting; first account is admin; `HOMY_ADMIN_EMAILS`
- [x] 1.4 `AdminAuth` and `/instance` routes; `/health` signup and first run; `/me.is_admin`
- [x] 1.5 Sign out without a household
- [x] 1.6 Integration tests (`tests/instance.rs`)

## 2. App
- [x] 2.1 Core hooks and EN/FR strings
- [x] 2.2 `/admin` page: households, users, settings; "Installation" in the user menu
- [x] 2.3 Register screen for invite-only servers
- [x] 2.4 Self-hosting docs

## 3. Tests
- [x] 3.1 E2E (`e2e/tests/admin.spec.ts`, own `admin` project): lists and delete, non-admin, settings
