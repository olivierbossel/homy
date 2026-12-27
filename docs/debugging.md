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

The agent has four tools. Each reads the household; an installation admin's agent can ask for
`scope: "installation"`.

| Tool | Answers |
|---|---|
| `logs_overview` | What fails, how often, since when, in which version; recent restarts and settings changes |
| `logs_search` | Entries by time, level, app, event, code, route, member or words |
| `logs_trace` | Everything one action caused: the request, its jobs, their calls to outside services |
| `server_health` | Version, commit, queue, when each service last answered; for admins also database and disk |

A good order: `logs_overview`, then `logs_trace` on the `latest_trace` of what looks wrong, then
`logs_search` to see when it began. Every answer of Homy's API has its trace in `X-Trace-Id`.

If the logs say too little, an admin can record everything for a few hours in Installation → Logs, then
do again what failed.

## Fix

`server_health` gives the version and commit to check out. An event's name (`job.failed`) can be searched
in the code, and a panic carries its file and line.
