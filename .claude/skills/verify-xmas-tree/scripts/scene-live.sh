#!/usr/bin/env bash
# Builds the site, serves it on its own port, and judges the tree's scene in real Chrome: the
# intro opens on the calendar GitHub answered, its busiest days pop into ornaments, it rises to be
# the sky while its green days fall into the 3D tree, the snow falls from the sky and settles, taps
# drop snow where they touch and it lands without jumping, instant under Reduce Motion, and the
# box grid without WebGPU.
# Calls real GitHub: GITHUB_TOKEN must be valid.
# Usage: .claude/skills/verify-xmas-tree/scripts/scene-live.sh [githubUser]   (default torvalds)
# Honors VERIFY_PORT (default 8798). Run in the foreground with a 600 s timeout.
set -uo pipefail
DIR="$(cd "$(dirname "$0")" && pwd)"; ROOT="$(cd "$DIR/../../../.." && pwd)"; cd "$ROOT"
export PATH="$HOME/.bun-1.4.2/bin:$HOME/.cargo/bin:$PATH"
PORT="${VERIFY_PORT:-8798}"; USER_NAME="${1:-torvalds}"
OUT="$ROOT/.exact/evidence/$(date -u +%Y%m%dT%H%M%SZ)-scene-live"; mkdir -p "$OUT"
if lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t >/dev/null 2>&1; then echo "REFUSED: port $PORT is in use. Pick another with VERIFY_PORT."; exit 1; fi
bun exact.mjs web-build --out dist >"$OUT/build.log" 2>&1 || { echo "FAILED: web-build. See $OUT/build.log"; exit 1; }
bun exact.mjs serve dist --port "$PORT" >"$OUT/serve.log" 2>&1 &
SERVER=$!
trap 'kill "$SERVER" 2>/dev/null' EXIT
for _ in $(seq 1 30); do curl -s -o /dev/null "http://127.0.0.1:$PORT/" && break; sleep 1; done
node "$DIR/scene-live.mjs" "http://127.0.0.1:$PORT" "$USER_NAME" "$OUT" | tee "$OUT/result.txt"
code=${PIPESTATUS[0]}
echo "$OUT"
exit "$code"
