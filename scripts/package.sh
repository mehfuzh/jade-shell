#!/usr/bin/env bash
# Build dist/jade-shell.zip: a self-contained copy of the working tree that
# can be edited, run and tested without a container or network.
set -euo pipefail
cd "$(dirname "$0")/.."
command -v zip >/dev/null 2>&1 || { echo "zip not found" >&2; exit 1; }

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$STAGE/jade-shell" dist
cp -R jade.sh themes container scripts README.md AGENTS.md LICENSE \
  .gitignore .dockerignore "$STAGE/jade-shell/"
OUT="$PWD/dist/jade-shell.zip"
rm -f "$OUT"
(cd "$STAGE" && zip -qr "$OUT" jade-shell -x '*.DS_Store')
echo "==> $OUT"
