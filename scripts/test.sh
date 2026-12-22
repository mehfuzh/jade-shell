#!/usr/bin/env bash
# jade-shell smoke test. Needs no container and no network, and runs from
# any checkout or unzipped copy. Everything is written to a throwaway HOME.
# Also runs inside the image build (container/Containerfile).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PY="$(command -v python3 || true)"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
export HOME="$WORK/home"
mkdir -p "$HOME" "$WORK/bin" "$WORK/empty"
unset JADE_OFFLINE JADE_GENERATE JADE_PORTABLE THEME

# Report "kitty isn't running", so a test never recolors real windows, and
# use system tools only, so results don't depend on an installed Starship.
printf '#!/bin/sh\nexit 1\n' > "$WORK/bin/pgrep"
chmod +x "$WORK/bin/pgrep"
export PATH="$WORK/bin:/usr/bin:/bin"

KITTY="$HOME/.config/kitty/current-theme.conf"
ITERM="$HOME/Library/Application Support/iTerm2/DynamicProfiles"
LOG="$WORK/log"

fail() { echo "FAIL: $1" >&2; [[ ! -f "$LOG" ]] || cat "$LOG" >&2; exit 1; }
jade() { "$BASH" "$ROOT/jade.sh" "$@" < /dev/null > "$LOG" 2>&1; }

echo "=== manifest theme (osaka-jade) ==="
jade --theme osaka-jade --offline || fail "jade.sh exited nonzero"
grep -q "Starship not installed — skipping" "$LOG" || fail "starship skip"
grep -q "Applied (osaka-jade)" "$LOG" || fail "apply"
grep -qE "background[[:space:]]+#111c18" "$KITTY" || fail "kitty theme from manifest"
test ! -e "$HOME/.local/bin/jsh" || fail "jsh installed without --install"

echo "=== embedded-palette fallback (jade) ==="
jade --theme jade --offline || fail "fallback run exited nonzero"
grep -q "Applied (jade)" "$LOG" || fail "fallback apply"
grep -qE "background[[:space:]]+#1b1f1a" "$KITTY" || fail "kitty fallback theme"

echo "=== generate mode ==="
jade --generate || fail "generate exited nonzero"
grep -q "Generated (osaka-jade)" "$LOG" || fail "generate default theme"
test -f "$HOME/.config/starship.toml" || fail "generate starship.toml"

(HOME="$WORK/new"; jade --theme dracula --generate) || fail "generate into a missing HOME"
test -f "$WORK/new/.config/kitty/kitty.conf" || fail "generate did not create HOME"
test ! -e "$WORK/new/.zshrc" || fail "generate wrote .zshrc"

echo "=== --out ==="
BEFORE="$(find "$HOME" -type f -exec cksum {} + | sort)"
(cd "$WORK" && jade --out "my out" --theme dracula) || fail "--out exited nonzero"
grep -qx "# dracula theme for kitty" "$WORK/my out/.config/kitty/current-theme.conf" || fail "--out kitty theme"
test -s "$WORK/my out/.config/starship.toml" || fail "--out starship.toml"
(cd "$WORK" && jade --uninstall --out "my out") || fail "--uninstall --out exited nonzero"
test ! -e "$WORK/my out/.config/kitty/kitty.conf" || fail "--uninstall --out left files"
[[ "$(find "$HOME" -type f -exec cksum {} + | sort)" == "$BEFORE" ]] || fail "--out changed HOME"
if jade --theme dracula --out; then fail "--out without a folder was accepted"; fi

echo "=== every theme ==="
THEMES="$(sed -n 's/^ *THEME_LIST=(\(.*\))$/\1/p' "$ROOT/jade.sh")"
[[ -n "$THEMES" ]] || fail "could not read THEME_LIST"
for t in $THEMES; do
  jade --theme "$t" --generate || fail "$t exited nonzero"
  grep -qx "# $t theme for kitty" "$KITTY" || fail "$t kitty theme"
  [[ "$(grep -cE '^color[0-9]+ +#[0-9a-fA-F]{6}$' "$KITTY")" == 16 ]] || fail "$t needs 16 colors"
  test -s "$ITERM/jade-shell-$t.json" || fail "$t iterm2 profile"
done
if [[ -n "$PY" ]]; then
  "$PY" - "$ITERM"/*.json > "$LOG" 2>&1 <<'P' || fail "iterm2 profile is not valid JSON"
import json, sys
for f in sys.argv[1:]:
    p = json.load(open(f, encoding="utf-8"))["Profiles"][0]
    assert all("Ansi %d Color" % i in p for i in range(16)), f
P
else
  echo "SKIPPED: iTerm2 JSON check (python3 not found)"
fi

echo "=== outside a checkout ==="
if (cd "$WORK/empty" && "$BASH" < "$ROOT/jade.sh") > "$LOG" 2>&1; then fail "ran without a checkout"; fi
grep -q "git clone" "$LOG" || fail "no clone hint"

echo "ALL TESTS PASSED"
