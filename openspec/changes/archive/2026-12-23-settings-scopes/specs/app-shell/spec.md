## MODIFIED Requirements

### Requirement: Household settings
Settings SHALL be two pages. **Settings** holds only what affects the member: preferences, digest,
usage, their mailboxes, linking their own chats, their phones, their agent/API tokens, and each
app's personal preferences. **Household settings** holds what applies to everyone in the household:
name and currency, members and invitations, apps, chat channels, AI, categories, storage, background
activity, and each app's household settings. Each page SHALL say whom it affects, and each section
SHALL have its own address. Owners and admins SHALL be able to edit the household name and currency,
invite people with a copyable single-use code, and remove members. Every person SHALL be able to
create, copy once, and revoke agent/API tokens, and choose language (English, French) and theme
(light, dark, system).

#### Scenario: Token shown once
- **WHEN** a person creates an API token
- **THEN** the secret is shown with a copy button and is not shown again in the token list

#### Scenario: Two pages
- **WHEN** the owner opens Settings
- **THEN** it lists only their own sections, and Household settings has its own entry at the
  bottom of the menu

#### Scenario: Minimal household page for a member
- **WHEN** a member who is not owner or admin opens Household settings
- **THEN** they see General (the name and currency read-only, and Leave household), Members, and
  Categories when Money is on; any other section's address sends them to General

#### Scenario: Old links
- **WHEN** someone opens `/settings?tab=email`
- **THEN** Settings → Email opens; `?tab=channels` opens Household settings → Channels for the owner
  and admins, and Settings → Messaging for others

#### Scenario: On a phone
- **WHEN** a member opens either settings page on a phone
- **THEN** the list of sections shows first, and a section opens on its own with a way back

### Requirement: Shell follows enabled apps
The navigation, mobile dock, "More" sheet, command palette and Today SHALL only show enabled apps.
Household settings SHALL have an Apps section: editable for the owner, read-only for admins.

#### Scenario: Owner turns Budget off
- **WHEN** the owner turns Budget off in Household settings → Apps
- **THEN** Budget leaves the navigation, the palette and Today without reloading the app
