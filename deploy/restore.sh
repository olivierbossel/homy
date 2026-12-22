#!/usr/bin/env bash
# Restore a Homy backup made by backup.sh. Replaces the current database and files.
#   ./restore.sh backups/homy-backup-20261222-031500.tar.gz [--yes]
set -euo pipefail
cd "$(dirname "$0")"
archive="${1:-}"
[ -f "$archive" ] || { echo "usage: $0 <homy-backup-*.tar.gz> [--yes]" >&2; exit 1; }
if [ "${2:-}" != "--yes" ]; then
  read -r -p "This replaces Homy's current data with $archive. Continue? [y/N] " ok
  [ "$ok" = "y" ] || [ "$ok" = "Y" ] || exit 1
fi
dc() { docker compose "$@"; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
tar -C "$work" -xzf "$archive"
[ -f "$work/db.dump" ] && [ -f "$work/files.tar" ] || { echo "not a Homy backup" >&2; exit 1; }
[ -f .env ] || { [ -f "$work/env" ] && cp "$work/env" .env && echo "restored .env"; }

dc up -d db
until dc exec -T db pg_isready -U homy -d homy >/dev/null 2>&1; do sleep 1; done
dc stop homy || true

echo "restoring database"
dc exec -T db psql -U homy -d postgres -v ON_ERROR_STOP=1 -q \
  -c "DROP DATABASE IF EXISTS homy WITH (FORCE)" -c "CREATE DATABASE homy OWNER homy"
dc exec -T db pg_restore -U homy -d homy --no-owner --exit-on-error < "$work/db.dump"

echo "restoring files"
dc run --rm --no-deps -T --entrypoint sh homy -c 'find /data -mindepth 1 -delete && tar -C /data -xf -' < "$work/files.tar"

dc up -d homy
echo "restored $archive"
