#!/usr/bin/env bash
# Package the working tree as a zip that needs no network.
#   scripts/package.sh                       dist/jade-shell.zip: code only, no container needed
#   scripts/package.sh --image [arm64|amd64] dist/jade-shell-<arch>.zip: adds a prebuilt image,
#                                            so ./jade.sh runs without building one
set -euo pipefail
cd "$(dirname "$0")/.."
usage() { echo "Usage: scripts/package.sh [--image [arm64|amd64]]" >&2; exit 1; }
command -v zip >/dev/null 2>&1 || { echo "zip not found" >&2; exit 1; }

ARCH=""
case "${1:-}" in
  "") ;;
  --image)
    case "${2:-$(uname -m)}" in
      arm64|aarch64) ARCH=arm64 ;;
      amd64|x86_64) ARCH=amd64 ;;
      *) usage ;;
    esac ;;
  *) usage ;;
esac

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$STAGE/jade-shell" dist
cp -R jade.sh themes container scripts README.md AGENTS.md LICENSE \
  .gitignore .dockerignore "$STAGE/jade-shell/"
rm -f "$STAGE"/jade-shell/container/image-*.tar

if [[ -n "$ARCH" ]]; then
  if command -v container >/dev/null 2>&1; then
    RUNTIME=container
    container build --help >/dev/null 2>&1 || container system start
  elif command -v docker >/dev/null 2>&1; then
    RUNTIME=docker
  else
    echo "--image needs Apple 'container' or docker" >&2; exit 1
  fi
  echo "==> Building the $ARCH image with $RUNTIME"
  "$RUNTIME" build --platform "linux/$ARCH" -t "jade-shell:$ARCH" -f container/Containerfile .
  "$RUNTIME" image save -o "$STAGE/jade-shell/container/image-$ARCH.tar" "jade-shell:$ARCH"
fi

OUT="$PWD/dist/jade-shell${ARCH:+-$ARCH}.zip"
rm -f "$OUT"
(cd "$STAGE" && zip -qr "$OUT" jade-shell -x '*.DS_Store')
echo "==> $OUT"
