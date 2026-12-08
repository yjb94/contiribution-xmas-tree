#!/usr/bin/env bash
# Read-only. Answers "can this checkout build and verify the Exact app?".
# Usage: .claude/skills/verify-xmas-tree/scripts/doctor.sh
# Exit 0 when every check passes, 1 otherwise.
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$ROOT"
export PATH="$HOME/.bun-1.4.2/bin:$HOME/.cargo/bin:$PATH"
fail=0
ok()  { echo "ok    $*"; }
bad() { echo "FAIL  $*"; fail=1; }

if command -v bun >/dev/null && [ "$(printf '%s\n' 1.4.2 "$(bun --version)" | sort -V | head -1)" = 1.4.2 ]; then ok "bun $(bun --version)"
else bad "Bun >= 1.4.2 is required; found $(bun --version 2>/dev/null || echo none). Put 1.4.2 in ~/.bun-1.4.2/bin or on PATH"; fi

if command -v rustup >/dev/null; then ok "rustup found"; else bad "rustup is not on PATH (expected in ~/.cargo/bin). Install it from https://rustup.rs"; fi

if [ -e .exact/checkout/scripts/app-cli.mjs ]; then ok "Exact checkout: $(readlink .exact/checkout 2>/dev/null) at $(git -C .exact/checkout rev-parse --short HEAD 2>/dev/null)"
else bad "no Exact checkout at .exact/checkout. Clone https://github.com/expo/exact beside this repo (../exact), then run: bun exact.mjs --help"; fi

if [ $fail -eq 0 ]; then
  out="$(bun .exact/checkout/scripts/exact.mjs setup --check --platform web 2>&1)"
  if echo "$out" | grep -q "^MISSING"; then bad "Exact web toolchain is incomplete. Run: bun .exact/checkout/scripts/exact.mjs setup --platform web"; echo "$out" | grep "^MISSING" | sed 's/^/      /'
  else ok "Exact web toolchain matches the checkout"; fi
fi

TOKEN="${GITHUB_TOKEN:-$(sed -n 's/^GITHUB_TOKEN=//p' .env.local .env 2>/dev/null | head -1)}"
TOKEN="${TOKEN%\"}"; TOKEN="${TOKEN#\"}"; TOKEN="${TOKEN%\'}"; TOKEN="${TOKEN#\'}"
if [ -z "$TOKEN" ]; then bad "no GITHUB_TOKEN in the environment, .env.local or .env. Tests still pass (they fake GitHub's reply); a live drive cannot load any tree"
else
  body="$(curl -s --max-time 20 -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
    -d '{"query":"{ viewer { __typename } }"}' https://api.github.com/graphql)"
  if echo "$body" | grep -q '"__typename":"User"'; then ok "GITHUB_TOKEN is accepted by api.github.com/graphql"
  else bad "GITHUB_TOKEN was rejected by GitHub. Tests still pass (they fake GitHub's reply); a live drive cannot load any tree"; fi
fi
exit $fail
