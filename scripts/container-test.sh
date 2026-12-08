#!/usr/bin/env bash
# jade-shell smoke test, meant to run inside the container image
# (container/Containerfile) — never on your real machine: it writes
# configs into $HOME, which is /root inside the image.
set -euo pipefail
cd /jade

fail() { echo "FAIL: $1" >&2; exit 1; }

echo "=== manifest theme (osaka-jade) ==="
bash jade.sh --theme osaka-jade --offline > /tmp/jade.log 2>&1 || fail "jade.sh exited nonzero"
grep -q "Offline mode — skipping kitty install"  /tmp/jade.log || fail "kitty offline skip"
grep -q "Offline mode — skipping font download"  /tmp/jade.log || fail "font offline skip"
grep -q "Offline mode — skipping Starship install" /tmp/jade.log || fail "starship offline skip"
grep -q "Applied (osaka-jade)"                    /tmp/jade.log || fail "apply"
grep -qE "background[[:space:]]+#111c18" "$HOME/.config/kitty/current-theme.conf" || fail "kitty theme from manifest"
grep -q "Ansi 15 Color" "$HOME/Library/Application Support/iTerm2/DynamicProfiles/jade-shell-osaka-jade.json" \
  || fail "iterm2 dynamic profile"
python3 - <<'PY' || fail "iterm2 profile is not valid JSON"
import json, sys
json.load(open("/root/Library/Application Support/iTerm2/DynamicProfiles/jade-shell-osaka-jade.json"))
PY

echo "=== embedded-palette fallback (jade) ==="
bash jade.sh --theme jade --offline > /tmp/jade2.log 2>&1 || fail "fallback run exited nonzero"
grep -q "Applied (jade)" /tmp/jade2.log || fail "fallback apply"
grep -qE "background[[:space:]]+#1b1f1a" "$HOME/.config/kitty/current-theme.conf" || fail "kitty fallback theme"

echo "=== install path ==="
test -x "$HOME/.local/bin/jsh" || fail "jsh not installed"
test -f "$HOME/.local/share/jade/themes/osaka-jade.json" || fail "manifest not shipped"

echo "ALL CONTAINER TESTS PASSED"
