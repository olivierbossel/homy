#!/usr/bin/env bash
# Back up Homy: database dump + stored files + .env, in one archive. Safe to run from cron:
#   15 3 * * *  cd /opt/homy/deploy && ./backup.sh >> backups/backup.log 2>&1
set -euo pipefail
cd "$(dirname "$0")"
# shellcheck source=/dev/null
[ -f .env ] && set -a && . ./.env && set +a
BACKUP_DIR="${BACKUP_DIR:-./backups}"
BACKUP_KEEP="${BACKUP_KEEP:-14}"
dc() { docker compose "$@"; }

stamp=$(date +%Y%m%d-%H%M%S)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$BACKUP_DIR"

echo "homy backup $stamp"
dc exec -T db pg_dump -U homy -d homy -Fc > "$work/db.dump"
# Files live in the homy-data volume; read them through the running container.
dc exec -T homy tar -C /data -cf - . > "$work/files.tar"
[ -f .env ] && cp .env "$work/env"
tar -C "$work" -czf "$BACKUP_DIR/homy-backup-$stamp.tar.gz" .
chmod 600 "$BACKUP_DIR/homy-backup-$stamp.tar.gz"
echo "wrote $BACKUP_DIR/homy-backup-$stamp.tar.gz ($(du -h "$BACKUP_DIR/homy-backup-$stamp.tar.gz" | cut -f1))"

# Keep the newest $BACKUP_KEEP archives.
find "$BACKUP_DIR" -maxdepth 1 -name 'homy-backup-*.tar.gz' -print | sort -r | tail -n +"$((BACKUP_KEEP + 1))" |
  while read -r old; do rm -f "$old" && echo "removed $old"; done
