#!/usr/bin/env bash
# Smoke test of a release binary with its built-in database:
#   scripts/smoke-binary.sh <path to homy-server>
# First start makes the database and serves the web app; a second server on the same folder is
# refused; `backup` works while it runs; SIGTERM stops Postgres too; a restart keeps the data.
set -euo pipefail
# With pipefail, no `grep -q` after a pipe: it stops reading at the first match, and the command
# before it then fails to write the rest.
bin="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
data="$(mktemp -d)"
port=18787
export HOMY_DATA_DIR="$data" HOMY_BIND="127.0.0.1:$port" HOMY_ALLOW_SIGNUP=true
# Empty, not unset: the server reads a `.env` in its folder or any parent, and never lets it
# override a variable that is already set. Run from the data folder too, away from any `.env`.
export DATABASE_URL=""
# Nor the settings of a Homy installed on this computer.
export HOMY_CONFIG=""
unset HOMY_PG_RUNTIME
cd "$data"
log="$data/server.log"
cleanup() { [ -n "${pid:-}" ] && kill "$pid" 2>/dev/null || true; }
trap cleanup EXIT

start() {
  "$bin" >>"$log" 2>&1 &
  pid=$!
  for _ in $(seq 1 120); do
    curl -fsS "http://127.0.0.1:$port/api/health" >/dev/null 2>&1 && return 0
    kill -0 "$pid" 2>/dev/null || { cat "$log"; echo "server exited" >&2; exit 1; }
    sleep 1
  done
  cat "$log"; echo "server did not start" >&2; exit 1
}
stop() {
  kill -TERM "$pid"
  for _ in $(seq 1 30); do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
  if kill -0 "$pid" 2>/dev/null; then
    tail -50 "$log"; echo "the server did not stop within 30 s of SIGTERM" >&2; exit 1
  fi
  wait "$pid" || true
  pid=""
  if [ -f "$data/postgres/data/postmaster.pid" ]; then
    cat "$log"; echo "Postgres still running after the server stopped" >&2; exit 1
  fi
}

"$bin" version
start
[ -f "$data/postgres/data/PG_VERSION" ] || { cat "$log"; echo "not on the built-in database" >&2; exit 1; }
curl -fsS "http://127.0.0.1:$port/" | grep -i "<!doctype html" >/dev/null || { echo "web app not served" >&2; exit 1; }
curl -fsS -X POST "http://127.0.0.1:$port/api/auth/register" -H 'content-type: application/json' \
  -d '{"email":"smoke@example.com","name":"smoke","password":"correct horse battery","household_name":"Smoke"}' >/dev/null
# One port for the network, whatever else runs inside the computer.
if command -v lsof >/dev/null; then
  others="$(lsof -nP -a -p "$pid" -iTCP -sTCP:LISTEN | awk 'NR > 1 { print $9 }' | grep -vE "^(127\.0\.0\.1|\[::1\]):|:$port\$" || true)"
  [ -z "$others" ] || { echo "another port is open to the network: $others" >&2; exit 1; }
fi
if "$bin" >>"$log" 2>&1; then echo "a second server started on the same folder" >&2; exit 1; fi
"$bin" backup "$data/out/backup.tar.gz"
tar -tzf "$data/out/backup.tar.gz" | grep db.dump >/dev/null
stop
start
curl -fsS -X POST "http://127.0.0.1:$port/api/auth/login" -H 'content-type: application/json' \
  -d '{"email":"smoke@example.com","password":"correct horse battery"}' | grep token >/dev/null
stop
rm -rf "$data"
echo "smoke test passed"
