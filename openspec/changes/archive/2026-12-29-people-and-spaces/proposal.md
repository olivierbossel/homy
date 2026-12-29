# Pick people by their picture, and share with spaces

## Why
People are picked from lists of bare names. Sharing in Homy offers everyone or a choice of people, but not the spaces
a household already has: a member had to tick the same people again. Actions that delete looked like any other.

## What Changes
- Wherever a member picks a person, **their picture** is at the left of the name: the photo of their contact card, or
  their initials. Fields that suggest people (guests, email) have a list that shows them.
- The Share window offers **only me, some people, or spaces**. With several spaces, the item goes in the one space of
  everyone in them, which Homy finds or makes.
- Every action that takes something away is **red**.

## Impact
- Specs: `app-shell`, `spaces`.
- App: `components/person.tsx`, `components/share/people.tsx`, every selector of a person. No change on the server.
