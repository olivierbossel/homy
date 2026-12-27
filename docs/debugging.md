# Debugging Homy with an AI agent

Homy keeps what happens on the server (see Logs in [self-hosting.md](self-hosting.md)). An agent can
read it over MCP and find why something went wrong.

## Connect the agent

The address is your Homy address followed by `/mcp`; Settings → Agent & API tokens shows it.

- **Claude** (web, desktop, phone): Settings → Connectors → Add custom connector, and paste the address.
- **ChatGPT**: add a connector with that address and OAuth as the authentication.
- **Claude Code**: `claude mcp add --transport http homy https://homy.example.ch/mcp`, then `/mcp` to
  sign in.

Homy opens and asks what the agent may do. For debugging, allow **Read logs**; leave **Add and change
things** off, as log text can come from outside. Only a household's owner and the installation's admins
can allow logs.

Claude and ChatGPT on the web run on their makers' servers: they need Homy at a public HTTPS address.
Claude Code runs on your computer, so an address on your network is enough. An agent that can't sign in
can use an API token made with "Can read logs".

## Ask

> Something is wrong with mail since yesterday. Look into Homy's logs and tell me why.

The agent has these tools. Each reads the household; an installation admin's agent can ask for
`scope: "installation"`.

| Tool | Answers |
|---|---|
| `logs_issues` | Errors grouped into issues: open ones, the latest first |
| `logs_issue` | One issue: latest times, notes, what changed just before it began |
| `logs_reports` | What members reported in their own words; one report with what the app did just before |
| `logs_compare` | How often each issue happens in two periods or versions |
| `logs_update_issue` | Marks an issue fixed or ignored, or leaves a note (installation admins) |
| `logs_overview` | What fails, how often, since when, in which version; recent restarts and settings changes |
| `logs_search` | Entries by time, level, app, event, code, route, member or words |
| `logs_trace` | Everything one action caused: the request, its jobs, their calls to outside services |
| `server_health` | Version, commit, queue, when each service last answered; for admins also database and disk |

When a member said something, start with `logs_reports`. Otherwise a good order is `logs_issues`, then `logs_issue` on the one that matters, then `logs_trace` on one of its
examples. `logs_overview` also counts warnings, which make no issue. Every answer of Homy's API has its trace in `X-Trace-Id`.

If the logs say too little, an admin can record everything for a few hours in Installation → Logs, then
do again what failed.

## Errors of the app

The app sends its own crashes and unexpected failures (`app.crash`, `app.error`, `app.rejection`,
`app.request`, all with `source: "app"`), with the screen's pattern, its version and platform, and what
it did just before. While the server is away they wait on the device. Failed requests aren't among them:
the server logs those itself.

Their stack points into the built files. Each release has the source maps of its web app
(`homy-web-source-maps-<version>.tar.gz`; `/app/source-maps` in the Docker image, `apps/homy/dist-maps`
after a build), which Homy never serves. From the repository, at the entry's version:

```bash
node scripts/symbolicate.mjs dist-maps < stack.txt
```

It prints the stack with files and lines of the source.

## Reports of members

Anyone can say what went wrong: **Report a problem** in their menu, on the message of an unexpected
failure, or on the screen that replaces a page that crashed. The household's owner reads the reports in
Household → Logs, installation admins read all of them in Installation → Logs and mark them as handled.
**Copy for an AI agent** on a report copies the words, what the app did just before and the problems that
may be related.

## Fix

`server_health` gives the version and commit to check out. An event's name (`job.failed`) can be searched
in the code, and a panic carries its file and line.

Once the fix is released, mark the issue fixed in that version. It opens again by itself if it happens
there or later. `logs_compare` tells whether the fix held:

> Compare the logs of version 1.3.0 with 1.4.0. Is the mail problem gone?

## Hear about problems

Installation admins get a message in their linked chats, and by email when the server can send mail, for
a new issue, one that came back after a fix, and a sudden spike: at most one a day for each issue. They
also hear that a member reported something, without the words.
