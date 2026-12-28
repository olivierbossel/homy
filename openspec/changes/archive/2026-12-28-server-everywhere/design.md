## The database on Windows
sqlx has no Unix sockets on Windows. Postgres listens on a free port of 127.0.0.1, chosen at each start and written in
`postgres/run/port` for `homy-server backup`. The generated password protects it from other accounts, and `icacls` leaves
the `postgres` folder to the user and the system. What `pg_ctl` prints goes to files: Postgres inherits a pipe and
would keep it open for ever.

## Options become variables
`Config` keeps reading variables through a lookup. The lookup asks the command line, the environment, then the file, so
every existing variable still works, and `.env` with it. `--port` and `--listen` are the two halves of `HOMY_BIND`: each
comes from the first place that has one. A mistake stops the server and is named; an unknown option is one.

## Pipes, not a port
Homy Server talks to the server through stdin and stdout, which nobody else holds: no local API to protect, and one port
stays one port. stdin closing stops the server, so it can't outlive the program, and Windows, which has no SIGTERM,
gets a clean stop.

## Announcing
mDNS service `_homy._tcp` with `id`, `name` and `version`. The computer's name is said on the home network only;
`/api/health`, which the internet may see, gives a name only when the owner chose one. Docker's own network keeps mDNS
in: the guide says so.
