#!/usr/bin/env bash
# Build and smoke-test the jade-shell container image.
# Prefers Apple's Containerization CLI (`container`) — starting its system
# services itself if they aren't up — and falls back to Docker.
set -euo pipefail
cd "$(dirname "$0")/.."

RUNTIME=""
if command -v container >/dev/null 2>&1; then
  # Plugins are unavailable until the container system services are up;
  # start them and probe again. Never use sudo here: the apiserver is a
  # per-user launchd agent, and starting it as root registers it where
  # this user's CLI can't reach it ("XPC connection error").
  if ! container build --help >/dev/null 2>&1; then
    echo "==> Apple container services not running — starting them"
    container system start
  fi
  if container build --help >/dev/null 2>&1; then
    RUNTIME=container
  fi
fi
if [[ -z "$RUNTIME" ]] && command -v docker >/dev/null 2>&1; then
  RUNTIME=docker
fi
if [[ -z "$RUNTIME" ]]; then
  echo "No container runtime found (need Apple 'container' or docker)" >&2
  exit 1
fi

echo "==> Building jade-shell image with $RUNTIME"
$RUNTIME build -t jade-shell -f container/Containerfile .

echo "==> Running smoke test"
$RUNTIME run --rm jade-shell
