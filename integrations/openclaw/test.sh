#!/usr/bin/env bash
# Checks homy.sh against a running Homy (HOMY_URL and HOMY_TOKEN set). Uploads one small file.
set -euo pipefail
cd "$(dirname "$0")"
H=homy/scripts/homy.sh
fail() { echo "FAIL: $*" >&2; exit 1; }

grep -q '^- overview:' <<<"$("$H" tools)" || fail "tools lists overview"
grep -q '"bills"' <<<"$("$H" call overview)" || fail "overview returns bills"
set +e
"$H" call calendar '{"from":"2026-01-01","to":"2026-12-31"}' >/dev/null; code=$?
HOMY_TOKEN=nope "$H" tools 2>/dev/null; bad=$?
set -e
[ "$code" = 2 ] || fail "tool errors exit 2 (got $code)"
[ "$bad" = 1 ] || fail "bad tokens exit 1 (got $bad)"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
printf '%%PDF-1.4\n1 0 obj<<>>endobj\ntrailer<<>>\n%%%%EOF\n' > "$tmp/test.pdf"
id=$("$H" upload "$tmp/test.pdf" "homy.sh test")
[[ "$id" =~ ^[0-9a-f-]{36}$ ]] || fail "upload prints an id (got $id)"
grep -q '^status: ' <<<"$("$H" status "$id")" || fail "status prints the status"
curl -fsS -o /dev/null -X DELETE -H "authorization: Bearer $HOMY_TOKEN" "${HOMY_URL%/}/api/inbox/$id"
echo "ok"
