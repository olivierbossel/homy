---
name: homy
description: Household admin with Homy — bills, subscriptions, budget, calendar, contacts, shopping lists, and filing photos or PDFs of invoices and letters.
metadata:
  {
    "openclaw":
      {
        "emoji": "🏠",
        "requires": { "bins": ["curl"], "anyBins": ["jq", "python3"], "env": ["HOMY_URL", "HOMY_TOKEN"] },
        "primaryEnv": "HOMY_TOKEN",
      },
  }
---

# Homy

Homy is the family's self-hosted household platform. Use it whenever someone asks about bills to
pay, subscriptions, the budget or spending, bank transactions, household documents, the family
calendar, contacts, or the shopping list, and whenever they send a photo or PDF of a bill, receipt,
contract or letter.

Everything goes through `{baseDir}/scripts/homy.sh`. It reads `HOMY_URL` and `HOMY_TOKEN` from the
environment and acts as the member who owns the token.

## Asking and changing things

```bash
{baseDir}/scripts/homy.sh tools                                  # what Homy can do
{baseDir}/scripts/homy.sh call overview                          # what needs attention now
{baseDir}/scripts/homy.sh call list_bills '{"status":"open"}'
{baseDir}/scripts/homy.sh call add_bill '{"payee":"Garage du Lac","amount":680,"due_date":"2027-01-10"}'
{baseDir}/scripts/homy.sh call calendar '{"from":"2026-12-24","to":"2026-12-31"}'
{baseDir}/scripts/homy.sh call add_event '{"title":"Dentiste Tom","date":"2027-01-12","start_time":"14:30"}'
{baseDir}/scripts/homy.sh call add_shopping_items '{"text":"lait, 2 kg pommes, oeufs x6"}'
{baseDir}/scripts/homy.sh call search_contacts '{"query":"martin"}'
```

- Pass arguments as one JSON object in single quotes; dates are `YYYY-MM-DD`, amounts in major
  units (`84.50`). Run `tools` once to see every tool and its arguments.
- New bills, events and contacts are the member's own, and nobody else sees them. When the member
  says something is for the family ("add the school party to the family calendar"), pass
  `"space":"family"`; for a shared space, pass its name (see `list_spaces`).
- For "what's up", "what do I have to pay", or a morning summary, start with `overview`.
- Look things up before answering; never invent amounts or dates. To mark a bill paid, get its id
  from `list_bills` first.
- Results are JSON. Reply in the member's language, briefly, with amounts and dates written
  naturally ("CHF 84.50 by Thursday 31 December").
- Exit code 2 means the tool refused the input (the message says why); fix the arguments and try
  again once. Exit code 1 is a connection or token problem: tell the member what the script printed.
- When no tool does what the member asks (files, budgets, savings goals, chores, albums…), search the
  rest of Homy, read the operation's arguments, then run it with the tool it names:

  ```bash
  {baseDir}/scripts/homy.sh call find_operations '{"query":"savings goal"}'
  {baseDir}/scripts/homy.sh call find_operations '{"operation":"create_goal"}'
  {baseDir}/scripts/homy.sh call operation_read '{"operation":"list_goals"}'
  ```
- Before `delete_event` or `operation_delete`, say exactly what will go and wait for the member's yes.

## Filing a photo or document

When a member sends a photo or PDF (an invoice, a receipt, a letter, a contract), upload the
saved attachment:

```bash
id=$({baseDir}/scripts/homy.sh upload /path/to/attachment.jpg "Sent by Claire on Telegram")
sleep 8
{baseDir}/scripts/homy.sh status "$id"
```

- Homy reads the file, recognises what it is and either files it (`status: filed`) or keeps it for
  a quick check in the app (`status: review`). `processing` means it is not finished: wait a few
  seconds and check again, at most three times.
- Confirm in one short message what Homy understood, e.g. "Got it: Swisscom bill, CHF 84.50, due
  31 December. It's waiting for a quick check in Homy." For `failed`, say the file could not be read
  and suggest a sharper photo.
- Upload each file separately. Never upload files the member did not send for this purpose.
