#!/usr/bin/env bash
# Homy client for agents. Needs curl, and jq or python3 to read JSON.
#   homy.sh tools                      list the tools and what they do
#   homy.sh call <tool> [json-args]    call a tool, e.g. call shopping_list '{}'
#   homy.sh upload <file> [note]       send a photo or PDF to the inbox; prints the item id
#   homy.sh status <inbox-id>          what the inbox made of an upload
# Env: HOMY_URL (e.g. https://homy.example.org), HOMY_TOKEN (a member API token),
#      HOMY_TZ (optional IANA time zone, default: the system's).
set -euo pipefail

die() { echo "homy: $*" >&2; exit 1; }

[ -n "${HOMY_URL:-}" ] || die "HOMY_URL is not set (the address of your Homy server)."
[ -n "${HOMY_TOKEN:-}" ] || die "HOMY_TOKEN is not set. Create one in Homy → Settings → Agents & API tokens."
command -v curl >/dev/null || die "curl is required."
BASE="${HOMY_URL%/}"

tz() {
  if [ -n "${HOMY_TZ:-}" ]; then echo "$HOMY_TZ"; return; fi
  if [ -L /etc/localtime ]; then readlink /etc/localtime | sed 's#.*zoneinfo/##'; return; fi
  if [ -f /etc/timezone ]; then cat /etc/timezone; return; fi
  echo UTC
}

# json <expression> : read stdin JSON with jq (or a small python3 equivalent for our expressions)
json() {
  if command -v jq >/dev/null; then jq -r "$1"; return; fi
  command -v python3 >/dev/null || { cat; return; }
  python3 -c '
import json, sys
expr, data = sys.argv[1], json.load(sys.stdin)
def get(d, path):
    for p in path:
        if d is None: return None
        d = d[int(p)] if isinstance(d, list) else d.get(p)
    return d
if expr == "tools":
    for t in data["result"]["tools"]: print("- %s: %s" % (t["name"], t["description"]))
elif expr == "status":
    e = data.get("extraction") or {}
    m = e.get("money") or {}
    print("status: %s" % data["status"])
    for k, v in (("kind", data.get("filed_as") or data.get("suggested_kind")), ("title", e.get("title")), ("payee", m.get("payee")), ("amount", m.get("amount") and "%s %s" % (m.get("amount"), (m.get("currency") or "").upper())), ("due", m.get("due_date")), ("error", data.get("error"))):
        if v: print("%s: %s" % (k, v))
else:
    v = get(data, [p for p in expr.lstrip(".").replace("[", ".").replace("]", "").split(".") if p])
    print("" if v is None else (v if isinstance(v, str) else json.dumps(v)))
' "$1"
}

# http <curl args...> : prints the body; fails with a readable message on HTTP errors
http() {
  local out code body
  out=$(curl -sS -w '\n%{http_code}' -H "authorization: Bearer $HOMY_TOKEN" "$@") || die "cannot reach $BASE"
  code="${out##*$'\n'}"
  body="${out%$'\n'*}"
  case "$code" in
    2*) printf '%s' "$body" ;;
    401) die "the token was refused (revoked or wrong). Create a new one in Homy → Settings → Agents & API tokens." ;;
    *) die "HTTP $code: $body" ;;
  esac
}

rpc() {
  http -X POST "$BASE/mcp" -H 'content-type: application/json' -H "x-timezone: $(tz)" --data-binary "$1"
}

cmd="${1:-}"
shift || true
case "$cmd" in
  tools)
    resp=$(rpc '{"jsonrpc":"2.0","id":1,"method":"tools/list"}')
    if command -v jq >/dev/null; then
      printf '%s' "$resp" | jq -r '.result.tools[] | "- \(.name): \(.description)"'
    else
      printf '%s' "$resp" | json tools
    fi
    ;;
  call)
    tool="${1:-}"; args="${2:-}"
    [ -n "$tool" ] || die "usage: homy.sh call <tool> [json-args]"
    [[ "$tool" =~ ^[a-z_]+$ ]] || die "invalid tool name: $tool"
    [ -n "$args" ] || args='{}'
    resp=$(rpc "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"$tool\",\"arguments\":$args}}")
    err=$(printf '%s' "$resp" | json '.error.message')
    [ -z "$err" ] || [ "$err" = "null" ] || die "$err"
    text=$(printf '%s' "$resp" | json '.result.content[0].text')
    printf '%s\n' "$text"
    [ "$(printf '%s' "$resp" | json '.result.isError')" != "true" ] || exit 2
    ;;
  upload)
    file="${1:-}"; note="${2:-}"
    [ -f "$file" ] || die "usage: homy.sh upload <file> [note] (file not found: $file)"
    http -X POST "$BASE/api/inbox" -F "file=@$file" --form-string "note=$note" --form-string "source=agent" |
      json '.id'
    ;;
  status)
    id="${1:-}"
    [[ "$id" =~ ^[0-9a-fA-F-]{36}$ ]] || die "usage: homy.sh status <inbox-id>"
    body=$(http "$BASE/api/inbox/$id")
    if command -v jq >/dev/null; then
      printf '%s' "$body" | jq -r '"status: \(.status)",
        (if (.filed_as // .suggested_kind) then "kind: \(.filed_as // .suggested_kind)" else empty end),
        (.extraction.title // empty | "title: \(.)"),
        (.extraction.money.payee // empty | "payee: \(.)"),
        (if .extraction.money.amount then "amount: \(.extraction.money.amount) \((.extraction.money.currency // "") | ascii_upcase)" else empty end),
        (.extraction.money.due_date // empty | "due: \(.)"),
        (.error // empty | "error: \(.)")'
    else
      printf '%s' "$body" | json status
    fi
    ;;
  *)
    sed -n '2,8p' "$0" | sed 's/^# \{0,1\}//'
    [ -z "$cmd" ] || [ "$cmd" = "help" ] || exit 1
    ;;
esac
