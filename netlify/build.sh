#!/usr/bin/env bash
# Builds the static site into dist/ on a machine that has only bash, git, curl and a C toolchain:
# Netlify's build image, or a fresh clone anywhere. Each step skips what is already installed.
set -euo pipefail

app=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$app"

step() { printf '\n==> [%4ds] %s\n' "$SECONDS" "$*"; }
fail() { printf '\nnetlify/build.sh: %s\n' "$*" >&2; exit 1; }

commit=$(sed -n 's/^const commit = "\([0-9a-f]\{40\}\)";$/\1/p' exact.mjs)
bun_version=$(sed -n 's/^ensureBun("\([0-9.]*\)");$/\1/p' exact.mjs)
[ -n "$commit" ] || fail "exact.mjs records no Exact commit (const commit = \"<sha>\")"
[ -n "$bun_version" ] || fail "exact.mjs records no Bun version (ensureBun(\"<version>\"))"

step "Exact $commit, Bun $bun_version, $(getconf _NPROCESSORS_ONLN) CPUs"

step "GitHub token"
if [ -z "${GITHUB_TOKEN:-}" ] && [ -n "${EXPO_PUBLIC_GITHUB_API_KEY:-}" ]; then
  export GITHUB_TOKEN="$EXPO_PUBLIC_GITHUB_API_KEY"
  echo "GITHUB_TOKEN is taken from EXPO_PUBLIC_GITHUB_API_KEY, the Expo app's name for it"
fi
[ -n "${GITHUB_TOKEN:-}" ] || fail "GITHUB_TOKEN is not set. The site inlines it at build time and every GitHub lookup fails without it: add GITHUB_TOKEN to the site's environment variables."
echo "GITHUB_TOKEN is set"

step "Bun $bun_version"
bun="$HOME/.bun-$bun_version/bin/bun"
if [ ! -x "$bun" ]; then
  curl -fsSL https://bun.sh/install | BUN_INSTALL="$HOME/.bun-$bun_version" bash -s "bun-v$bun_version" >/dev/null \
    || fail "installing Bun $bun_version failed"
fi
export BUN="$bun" PATH="$(dirname "$bun"):$PATH"
bun --version

step "rustup"
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export PATH="$CARGO_HOME/bin:$PATH"
if ! command -v rustup >/dev/null; then
  curl -fsSL https://sh.rustup.rs | sh -s -- -y --no-modify-path --profile minimal --default-toolchain none \
    || fail "installing rustup failed"
fi
rustup --version 2>/dev/null

step "Exact checkout"
if [ -n "${EXACT:-}" ]; then
  have=$(git -C "$EXACT" rev-parse HEAD 2>/dev/null || true)
  [ "$have" = "$commit" ] || fail "EXACT=$EXACT is at ${have:-no commit}, but exact.mjs records $commit"
else
  export EXACT="$HOME/.cache/exact-checkout/$commit"
  if [ "$(git -C "$EXACT" rev-parse HEAD 2>/dev/null || true)" != "$commit" ]; then
    rm -rf "$EXACT"
    git init -q "$EXACT"
    git -C "$EXACT" fetch -q --depth 1 https://github.com/expo/exact.git "$commit" || fail "fetching Exact $commit failed"
    git -C "$EXACT" checkout -q --detach FETCH_HEAD
  fi
fi
echo "$EXACT"

step "Exact web toolchain (rustup toolchains, wasm-bindgen, Binaryen, node_modules, Chromium)"
bun exact.mjs --help >/dev/null
bun .exact/checkout/scripts/exact.mjs setup --platform web

step "web-build into dist/"
rm -rf dist
bun exact.mjs web-build --out dist
[ -f dist/index.html ] || fail "web-build finished without dist/index.html"

step "done: $(du -sh dist | cut -f1) in dist/"
