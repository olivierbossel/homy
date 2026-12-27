## Decisions
- **An agent acts as the member, with less.** Its rights are the member's, now, minus what the member
  left out. They are read again on every call, so a member who loses the owner role loses logs too.
- **Tokens work on `/mcp` only.** The usual sign-in of the API doesn't know them.
- **Public clients, PKCE, one-time refresh tokens.** Agents can't keep a secret. A refresh token that
  comes back after 60 seconds, or a code used twice, disconnects the agent; sooner, it is taken for a
  lost answer.
- **Only the member in person allows an agent.** An API token or an agent can't let another one in, nor
  make a token that reads logs.
- **Names prove nothing.** Anyone can register as "Claude", so the page shows where access goes.
- **Logs are data.** Every answer says not to follow instructions found in log text, since the same agent
  may hold tools that change things. Answers leave out whole entries to stay under the size limit.
- **Reading logs is logged.**

## Risks
- Anyone can register agents: at most 500 wait to be allowed, and those unused for a day are forgotten.
- Hosted agents need Homy's public HTTPS address; the settings say so.
