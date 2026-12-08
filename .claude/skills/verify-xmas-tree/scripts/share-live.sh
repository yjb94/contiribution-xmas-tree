#!/usr/bin/env bash
# Builds the site, serves it on its own port, and proves in real Chrome that Share Link
# writes the clean tree URL to the clipboard. Calls real GitHub: GITHUB_TOKEN must be valid.
# Usage: .claude/skills/verify-xmas-tree/scripts/share-live.sh [githubUser]   (default torvalds)
# Honors VERIFY_PORT (default 8799). Run in the foreground with a 120 s timeout.
set -uo pipefail
DIR="$(cd "$(dirname "$0")" && pwd)"; ROOT="$(cd "$DIR/../../../.." && pwd)"; cd "$ROOT"
export PATH="$HOME/.bun-1.4.2/bin:$HOME/.cargo/bin:$PATH"
PORT="${VERIFY_PORT:-8799}"; USER_NAME="${1:-torvalds}"
OUT="$ROOT/.exact/evidence/$(date -u +%Y%m%dT%H%M%SZ)-share-live"; mkdir -p "$OUT"
if lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t >/dev/null 2>&1; then echo "REFUSED: port $PORT is in use. Pick another with VERIFY_PORT."; exit 1; fi
bun exact.mjs web-build --out dist >"$OUT/build.log" 2>&1 || { echo "FAILED: web-build. See $OUT/build.log"; exit 1; }
bun exact.mjs serve dist --port "$PORT" >"$OUT/serve.log" 2>&1 &
SERVER=$!
trap 'kill "$SERVER" 2>/dev/null' EXIT
for _ in $(seq 1 30); do curl -s -o /dev/null "http://127.0.0.1:$PORT/" && break; sleep 1; done
node "$DIR/share-live.mjs" "http://127.0.0.1:$PORT" "$USER_NAME" "$OUT/share.png" | tee "$OUT/result.txt"
code=${PIPESTATUS[0]}
echo "$OUT"
exit "$code"
