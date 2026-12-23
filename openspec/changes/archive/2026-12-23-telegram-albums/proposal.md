## Why
A member who photographs a document of several pages sends the photos together, as a Telegram
album. Homy then makes one Inbox item for each photo, so a three-page lease becomes three
documents, and the chat gets three "reading" replies.

## What Changes
- **The photos of an album are handled together.** Telegram sends each photo of an album as its
  own message with the same `media_group_id`. The bot handles them as one message. When an album
  is cut at the end of a batch of updates, the bot waits up to a second for the rest.
- **An album of pages becomes one scanned PDF**, with a page per photo, when all of these hold:
  - Documents is on.
  - The sender scans chat photos (auto-crop on).
  - A page outline is found in every photo.

  The PDF uses the sender's scan mode, falling back to the household's. It goes to the Inbox as
  one item, and the chat gets one reply.
- **Other albums stay photos**: one Inbox item per photo, as before. A holiday album stays
  photos. The album's caption is the note of each item.
- Each Inbox item from a chat still gets its own follow-up message once it is read.

## Non-goals
Albums on WhatsApp, which sends each photo as a separate message with nothing grouping them.
Mixing documents (PDF files) into an album's scan.

## Impact
- Server:
  - `channels::telegram`: grouping by `media_group_id`, waiting for the rest of an album
  - `channels`: `Content::Album`, and `Outcome.watch` becomes a list
  - `documents::scans::photos_to_pdf`
- e2e:
  - the fake Telegram serves files (`getFile`)
  - `sendTelegram` and `telegramFile` helpers
