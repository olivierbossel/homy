## Storage
`app_settings(household_id, app, user_id NULL, settings JSONB, updated_at)` with a unique index on
`(household_id, app, coalesce(user_id, nil))`, so one table holds household settings (no user) and
member settings. An app defines a struct implementing `AppSettings` (`APP`, `Default`, `validate`);
missing fields take their default and an unreadable document falls back to the defaults, so a
setting added later needs no migration.

## Applying the settings
- Analysis: `Plan::of` treats a capability turned off in Photos like `Choice::Off`, so analysis,
  signatures and the analysed count follow. Turning a capability back on queues the backfill.
- Places: positions are always stored; turning places off clears the names and turning them on
  names the photos again inline, from the bundled list (a cheap query, so no job).
- Events: `group(moments, min, gap)` takes the household's values; off answers an empty list.
- Duplicates: off answers an empty list; the perceptual hash is still computed.
- Documents to the Inbox: checked by smart sorting and by the device upload path.
- People managers: changes to people and faces need an admin when set to admins; guests never.
- Default space: the member's own preference, then the household's (Mine only for a member).
- Video conversion: when off, a video that needs a transcode is kept without the H.264 copy; a
  remux still happens.

## Client
The sheet saves the whole object on each change. Tabs for People, Places, Events and Duplicates
are hidden when off. The manifest's optional `settings` component lets Settings → Apps link to it.
