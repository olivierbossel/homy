Homy speaks the [Model Context Protocol](https://modelcontextprotocol.io) at `/mcp`. An agent connected to it gets the tools of Homy's own assistant (look for a bill, read a document, add an event, fill the shopping list) and can search and use most of what the apps do.

## Connect an agent

The address is your Homy address followed by `/mcp`. **Settings → Agent & API tokens** shows it.

- **Claude** (web, desktop and phone): in the settings, open Connectors, add a custom connector and paste the address.
- **ChatGPT**: add a connector with that address, and choose OAuth.
- **Claude Code**: run the command below, then `/mcp` to sign in.

```sh
claude mcp add --transport http homy https://homy.example.org/mcp
```

Homy then opens and asks which household the agent may use, and what it may do there. Claude and ChatGPT on the web run on their makers' servers, so they need Homy at a public [HTTPS address](/docs/remote-access/). An agent on your own computer can use an address on your network.

An agent that can't sign in with OAuth can send an API token instead, as `Authorization: Bearer hk_…`.

## What it can see and do

An agent acts as the member who connected it, and never has more rights than that member has at the moment:

- It sees that member's own things and what is shared with them.
- Tools of apps that are turned off aren't listed.
- Without permission to change things, it only gets the tools that read. Deleting is a permission of its own, off unless you turn it on.
- Each calendar and address book has its own setting: no access, read, or read and change.
- Reading the server's logs is a separate permission, for owners and admins.

Members see their connected agents in the same settings, with the last time each was used, and can disconnect one at any time.

## The tools

What your server offers depends on the apps that are on. Among them:

| Area | Tools |
| --- | --- |
| Money | `money_overview`, `list_bills`, `add_bill`, `list_subscriptions`, `search_transactions`, `merchant_spending`, `forecast` |
| Documents | `search_documents`, `read_document`, `update_document`, `add_document_entry` |
| Calendar | `calendar`, `calendars`, `add_event`, `update_event`, `delete_event` |
| Contacts | `search_contacts`, `address_books`, `add_contact`, `update_contact` |
| Shopping | `shopping_list`, `add_shopping_items` |
| Todo | `my_todos`, `todo_list`, `add_todo_list`, `add_todo`, `update_todo`, `comment_todo` |
| Photos | `find_photos`, `search_photos` |
| Household | `overview`, `list_spaces`, `share_item` |
| Everything else | `find_operations`, `operation_read`, `operation_change`, `operation_delete` |

Ask an agent to list its tools to see the current ones, with their descriptions.

### Everything else

Tools cover what people ask for most. For the rest (files and folders, budgets, savings goals, chores, rewards and pocket money, photo albums, the trash…), an agent searches Homy's own [API](/docs/api-guide/) with `find_operations`, then runs what it found. New features are there as soon as your server has them, without connecting the agent again.

Reading, changing and deleting are three tools, so that Claude and others can ask you before the last two.

Some things stay with you: links for people without an account, passwords, members and their rights, connected accounts, settings of the server, and confirming a mail before it leaves. Calendars and address books are used through their own tools only, which follow the setting of each.

## For developers

The endpoint is streamable HTTP with JSON answers and no sessions. It speaks MCP 2026-07-28, and the versions from 2024-11-05 to 2025-11-25 for agents that start with `initialize`. Tools carry `readOnlyHint` and `destructiveHint`. A file sent to Homy can be up to 10 MB.

## Be careful with what it reads

Text inside a document or an email was written by someone else, and may try to give your agent orders. For an agent that reads a lot by itself, allow it to look things up but not to change them.
