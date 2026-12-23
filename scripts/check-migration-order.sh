#!/usr/bin/env bash
# A release may only add migrations numbered above the highest migration of the previous
# release: a server never meets a database with gaps it already passed. Within one release,
# parallel ranges are fine. Compares HEAD with the last v* tag (nothing to check before the
# first release).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
dir=server/crates/homy-db/migrations
last=$(git describe --tags --abbrev=0 --match 'v*' 2>/dev/null || true)
if [ -z "$last" ]; then
  echo "no release tag yet: nothing to check"
  exit 0
fi
released=$(git ls-tree --name-only "$last" "$dir/" | xargs -n1 basename | sort)
highest=$(echo "$released" | sed -n 's/^\([0-9]\{4\}\)_.*/\1/p' | sort -n | tail -1)
status=0
for f in $(ls "$dir"); do
  if ! echo "$released" | grep -qx "$f"; then
    n=${f%%_*}
    if [ "$((10#$n))" -le "$((10#$highest))" ]; then
      echo "error: $f is new since $last but not numbered above $highest" >&2
      status=1
    fi
  fi
done
# A released migration must never be edited or removed.
for f in $released; do
  if [ ! -f "$dir/$f" ]; then
    echo "error: $f was released in $last and is gone" >&2; status=1
  elif ! git diff --quiet "$last" -- "$dir/$f"; then
    echo "error: $f was released in $last and has changed" >&2; status=1
  fi
done
[ $status -eq 0 ] && echo "migrations ok against $last (highest released: $highest)"
exit $status
