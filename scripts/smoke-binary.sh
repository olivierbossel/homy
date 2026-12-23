#!/usr/bin/env bash
# Smoke test of a release binary with its built-in database:
#   scripts/smoke-binary.sh <path to homy-server>
# First start makes the database and serves the web app; a second server on the same folder is
# refused; `backup` works while it runs; SIGTERM stops Postgres too; a restart keeps the data.
set -euo pipefail
bin="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
data="$(mktemp -d)"
port=18787
export HOMY_DATA_DIR="$data" HOMY_BIND="127.0.0.1:$port" HOMY_ALLOW_SIGNUP=true
unset DATABASE_URL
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
  wait "$pid" || true
  pid=""
  if [ -f "$data/postgres/data/postmaster.pid" ]; then
    cat "$log"; echo "Postgres still running after the server stopped" >&2; exit 1
  fi
}

"$bin" version
start
curl -fsS "http://127.0.0.1:$port/" | grep -qi "<!doctype html" || { echo "web app not served" >&2; exit 1; }
curl -fsS -X POST "http://127.0.0.1:$port/api/auth/register" -H 'content-type: application/json' \
  -d '{"email":"smoke@example.com","name":"smoke","password":"correct horse battery","household_name":"Smoke"}' >/dev/null
if "$bin" >>"$log" 2>&1; then echo "a second server started on the same folder" >&2; exit 1; fi
"$bin" backup "$data/out/backup.tar.gz"
tar -tzf "$data/out/backup.tar.gz" | grep -q db.dump
stop
start
curl -fsS -X POST "http://127.0.0.1:$port/api/auth/login" -H 'content-type: application/json' \
  -d '{"email":"smoke@example.com","password":"correct horse battery"}' | grep -q token
stop
rm -rf "$data"
echo "smoke test passed"
