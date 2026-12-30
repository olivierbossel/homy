# Design

## Search and run, rather than a tool per route
Hundreds of tools would fill an agent's context and slow its choice. Four tools reach everything, and the tools written by
hand stay for what members ask for most. Reading, changing and deleting are separate tools because an agent's program asks
for confirmation per tool, from its hints.

## A route runs as for the app
The request is made inside the server, with the agent's `AuthContext` as an extension that nothing outside can set. Every
check of the route holds: rights, spaces, apps that are off. Only the `Auth` extractor takes it: routes for a signed-in
user or an installation admin refuse it.

## Open by area, closed by name
Default-open areas make new features follow by themselves. The risk is a new delicate route in an open area, so a test
looks for delicate words (share, link, password, mail…) and fails until someone decides. A new area is closed until decided.

## Calendars, address books and mail
Each has its own setting for agents, which only their tools check. Their routes stay closed.

## Left out
- Resources and prompts: tools do it all, and few programs show them.
- Client ID Metadata Documents: the server would fetch addresses given by strangers. Dynamic registration is deprecated in
  the protocol but still used by today's agents.
- `subscriptions/listen`: the list of tools changes rarely, and is asked again after five minutes.
