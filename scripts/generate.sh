#!/usr/bin/env bash
# Corporate-friendly theme generation: the ENTIRE jade.sh run happens
# inside a container (Apple `container` CLI or Docker). Nothing is
# installed on the host — no Homebrew, no binaries in any bin folder.
# The finished theme files land in dist/<theme>/ on the host, ready to
# copy into ~/.config with the bundled apply.sh (plain mkdir/cp).
#
#   scripts/generate.sh [theme] [outdir]     # default: osaka-jade dist/<theme>
set -euo pipefail
cd "$(dirname "$0")/.."

THEME="${1:-osaka-jade}"
OUT="${2:-dist/$THEME}"

RUNTIME=""
if command -v container >/dev/null 2>&1; then
  # Same probe as scripts/container.sh: never sudo — the apiserver is a
  # per-user launchd agent.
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

mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"

echo "==> Building jade-shell image with $RUNTIME"
$RUNTIME build -t jade-shell -f container/Containerfile .

echo "==> Generating theme '$THEME' inside the container"
$RUNTIME run --rm \
  -e JADE_THEME="$THEME" \
  --volume "$OUT:/out" \
  jade-shell \
  bash -c '
    set -euo pipefail
    export HOME=/gen
    mkdir -p "$HOME"
    bash jade.sh --theme "$JADE_THEME" --generate
    cp -R "$HOME/.config" /out/
    cp -R "$HOME/Library" /out/
    mkdir -p /out/themes
    cp /jade/themes/*.json /out/themes/
  '

# Host-side installer: only mkdir/cp/grep — no downloads, no new software.
cat > "$OUT/apply.sh" <<'APPLY'
#!/usr/bin/env bash
# Copy the container-generated jade-shell theme files into your home
# directory. Uses only mkdir/cp — safe on locked-down corporate machines.
set -euo pipefail
cd "$(dirname "$0")"

mkdir -p "$HOME/.config/kitty"
cp .config/kitty/kitty.conf .config/kitty/current-theme.conf "$HOME/.config/kitty/"
echo "==> kitty config installed (~/.config/kitty)"

cp .config/starship.toml "$HOME/.config/"
echo "==> starship.toml installed (~/.config)"

mkdir -p "$HOME/Library/Application Support/iTerm2/DynamicProfiles"
cp "Library/Application Support/iTerm2/DynamicProfiles/"*.json \
   "$HOME/Library/Application Support/iTerm2/DynamicProfiles/"
echo "==> iTerm2 dynamic profile installed (picked up automatically)"

mkdir -p "$HOME/.local/share/jade/themes"
cp themes/*.json "$HOME/.local/share/jade/themes/"
echo "==> theme manifests installed (~/.local/share/jade/themes)"

if command -v starship >/dev/null 2>&1; then
  if ! grep -q 'starship init' "$HOME/.zshrc" 2>/dev/null; then
    printf '\n# Starship prompt\neval "$(starship init zsh)"\n' >> "$HOME/.zshrc"
    echo "==> Starship hook added to ~/.zshrc"
  fi
else
  echo "    Starship not installed — starship.toml is in place for when it is."
fi

echo "Done. Restart kitty (or ctrl+shift+f5) / reopen iTerm2 to see the theme."
APPLY
chmod +x "$OUT/apply.sh"

echo ""
echo "==> Generated files in $OUT:"
echo "    .config/kitty/kitty.conf, .config/kitty/current-theme.conf"
echo "    .config/starship.toml"
echo "    Library/Application Support/iTerm2/DynamicProfiles/jade-shell-$THEME.json"
echo "    themes/*.json"
echo ""
echo "Apply them on this machine with:  $OUT/apply.sh"
echo "(or copy the files into ~/.config manually — they are plain config files)"
