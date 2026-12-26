## Why
Testing a feature between two members, or talking to the agent over WhatsApp or Telegram, means
signing in and out by hand and driving the fake channels with `curl`.

## What Changes
- In development the web app has a **Dev** button: simulated WhatsApp and Telegram chats with the
  agent, a mail device, and "Open as…", a new tab signed in as any member of the household.
- The fakes (`scripts/fakes`) keep each chat's history and serve a small API for these tools on
  loopback, only to the app's own address.
- The seed links both channels for every member allowed to use them.

## Non-goals
- Anything in the Homy server or in a built app: no sign-in as someone else exists there.

## Impact
- Specs: `dev-data`. Dev scripts, `apps/homy/src/dev`, and where the app keeps its preferences.
- New development dependencies: `pg` and `postal-mime`.
