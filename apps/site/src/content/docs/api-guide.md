Everything the Homy app does goes through its API, so your own scripts and tools can do it too. Your server describes the whole API at `/api/openapi.json` (OpenAPI 3.1), and the [API reference](/docs/api/) lists every endpoint.

## Make your first request

1. In Homy, open **Settings → Agent & API tokens** and create a token. It starts with `hk_` and is shown only once.
2. Keep your address and the token in two variables. The examples in the reference use the same names.

```sh
export HOMY_URL="https://homy.example.org"
export HOMY_TOKEN="hk_…"

curl "$HOMY_URL/api/shopping/lists" \
  -H "Authorization: Bearer $HOMY_TOKEN"
```

3. Add something to a list. Homy splits the text into items, with their quantities and aisles.

```sh
curl -X POST "$HOMY_URL/api/shopping/lists/LIST_ID/items" \
  -H "Authorization: Bearer $HOMY_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"text": "milk, 2 kg apples, eggs x6"}'
```

## What a token may do

A token acts as the member who made it, in one household. It sees their own things and what is shared with them, and nothing else. Give each person and each tool its own token, so you can revoke one without touching the others. You see when each was last used in the same settings.

Leaving a household, or being removed from it, ends its tokens.

## Sessions and households

The app signs in with `POST /api/auth/login` and gets a session token, sent the same way. A person in several households picks one for each request with the `X-Household-Id` header. An API token already belongs to one household and ignores it.

`GET /api/me` returns the person, their households and the apps they have.

## Apps that are off

A household turns apps on and off. The endpoints of an app that is off answer `404`, like something that doesn't exist. Ask `GET /api/me` first if your tool depends on an app.

## Spaces

Every item belongs to one space: the member's own, Family, or one shared by a few members. Lists return the spaces the member has selected. Many accept a `space` parameter to ask for one. What a member can't see answers `404`, never `403`, so your tool can't learn that it exists.

## Money, dates and ids

- An amount is an integer in the currency's smallest unit, with its currency beside it: `{"amount_minor": 14800, "currency": "CHF"}` is CHF 148.00.
- Times are in UTC, in ISO 8601. Dates without a time are `YYYY-MM-DD`.
- Ids are UUIDs.

## Errors

An error has a status that says what kind it is, and a body with a stable code and a message:

```json
{
  "error": {
    "code": "not_found",
    "message": "document not found"
  }
}
```

| Status | Meaning |
| --- | --- |
| `400` | Something in the request isn't valid. The message says what. |
| `401` | No token, or one that was revoked. |
| `403` | This member may not do that. |
| `404` | It doesn't exist, the member can't see it, or its app is off. |
| `409` | It conflicts with something: a name already used, a quota that is full, AI that isn't set up. |
| `422` | The body doesn't have the right shape: a field is missing or has the wrong type. This answer is plain text. |
| `429` | Too many attempts. Wait before trying again. |
| `500` | A problem on the server. Its details are in the logs, never in the answer. |
| `503` | Something Homy needs isn't available right now. |

Every answer has an `X-Trace-Id` header. An installation admin can search for it in **Installation → Logs** to see all that the request caused.

## Files

Send a file to the Inbox and Homy reads it, like one sent from the app. It waits there until the member accepts it, or is accepted at once when it is above the confidence they chose:

```sh
curl "$HOMY_URL/api/inbox" \
  -H "Authorization: Bearer $HOMY_TOKEN" \
  -F "file=@bill.pdf"
```

For large files on unreliable connections, [uploads](/docs/api/uploads/) go in parts and resume where they stopped.

## Open standards

You may not need the API at all. Homy also speaks:

- **CalDAV and CardDAV** at `/dav/`, for calendars and contacts, with an app password from Calendar or Contacts;
- **WebDAV**, to open Files like a folder on a computer;
- **iCalendar**: a private link to subscribe to a member's calendar;
- **MCP** at `/mcp`, for [AI agents](/docs/agents/).

## A TypeScript client

`packages/api-client` in the repository holds types generated from the same document. The API can still change between versions while Homy is at 0.x, so generate your own client from your server's `/api/openapi.json` when you build on it.
