#!/usr/bin/env bash
set -euo pipefail

# Works with macOS's stock bash 3.2: no associative arrays, no fractional
# `read -t` timeouts (bash 3.2 only accepts whole seconds there).

# ---------- Theme definitions ----------
  THEME_LIST=(github-dark dracula gruvbox-dark tokyo-night catppuccin-latte catppuccin-frappe catppuccin-macchiato catppuccin-mocha osaka jade osaka-jade retropc)

theme_desc() {
  local _td _d
  if _td="$(themes_dir "$1")"; then
    _d="$(manifest_get "$_td/$1.json" description)"
    [[ -n "$_d" ]] && { echo "$_d"; return 0; }
  fi
  case "$1" in
    github-dark)        echo "GitHub's dark palette" ;;
    dracula)            echo "Classic purple/pink" ;;
    gruvbox-dark)       echo "Warm retro groove" ;;
    tokyo-night)        echo "Cool neon blues" ;;
    catppuccin-latte)   echo "Light pastel" ;;
    catppuccin-frappe)  echo "Muted mocha" ;;
    catppuccin-macchiato) echo "Balanced latte" ;;
    catppuccin-mocha)   echo "Deep dark roast" ;;
    osaka)              echo "Tokyo Night Osaka" ;;
    jade)               echo "Calm greens" ;;
    osaka-jade)         echo "craftzdog / Omarchy Osaka Jade" ;;
    retropc)            echo "Omarchy RetroPC amber phosphor" ;;
  esac
}

is_theme() {
  local t
  for t in "${THEME_LIST[@]}"; do
    if [[ "$t" == "$1" ]]; then return 0; fi
  done
  return 1
}

usage() { local IFS='|'; echo "Usage: jade.sh [--theme ${THEME_LIST[*]}] [--out DIR] [--offline|--generate|--portable] | --install | --uninstall"; }

# ---------- Portable theme manifests ----------
# Each theme can live in themes/<name>.json (flat, one pair per line, the
# "ansi" array on a single line) — parsed with plain sed so there is no
# jq/JSON dependency. Any key not found falls back to the embedded
# palettes in theme_palette(), so a missing or partial manifest can
# never break the run.
# Share dir for manifests copied by --install (curl | bash installs).
JADE_SHARE_DIR="$HOME/.local/share/jade"

# Real directory of this script. `${0%/*}` breaks when invoked as
# `bash jade.sh` ($0 has no slash), so resolve it with dirname instead.
JADE_SCRIPT_DIR="$(cd "$(dirname "$0")" 2>/dev/null && pwd || echo .)"

themes_dir() { # theme -> dir holding its manifest, or fail
  local d
  for d in "$JADE_SCRIPT_DIR/themes" "$JADE_SHARE_DIR/themes"; do
    [[ -f "$d/$1.json" ]] && { echo "$d"; return 0; }
  done
  return 1
}

manifest_get() { # file key -> value ("#rrggbb" or plain string)
  sed -n "s/.*\"$2\"[[:space:]]*:[[:space:]]*\"\([^\"]*\)\".*/\1/p" "$1" | head -n1
}

manifest_ansi() { # file -> 16 colors space-separated
  sed -n 's/.*"ansi"[[:space:]]*:[[:space:]]*\[\([^]]*\)\].*/\1/p' "$1" \
    | head -n1 | tr -d '"' | tr ',' ' '
}

load_manifest() { # file; sets FGC BGC CUR URL SELF SELBG C0..C15 S* ; fails if unusable
  local f="$1" i=0 c
  FGC="$(manifest_get "$f" foreground)"  BGC="$(manifest_get "$f" background)"
  CUR="$(manifest_get "$f" cursor)"       URL="$(manifest_get "$f" url)"
  SELF="$(manifest_get "$f" selection_foreground)"
  SELBG="$(manifest_get "$f" selection_background)"
  SDIR="$(manifest_get "$f" dir)"        SOK="$(manifest_get "$f" ok)"
  SERR="$(manifest_get "$f" err)"         SBR="$(manifest_get "$f" branch)"
  SGI="$(manifest_get "$f" git)"          STIME="$(manifest_get "$f" duration)"
  [[ -n "$FGC" && -n "$BGC" && -n "$CUR" && -n "$SELF" && -n "$SELBG" && -n "$URL" ]] || return 1
  for c in $(manifest_ansi "$f"); do
    printf -v "C$i" '%s' "$c"
    i=$((i + 1))
  done
  (( i == 16 )) || return 1
  return 0
}

# ---------- iTerm2 renderer ----------
# iTerm2 auto-loads JSON "dynamic profiles" from this dir; components are
# 0..1 floats per key. Pure local file write — fine under --offline.
iterm_rgb() { # #rrggbb -> iTerm component JSON
  local h="${1#\#}" r g b
  r=$((16#${h:0:2})); g=$((16#${h:2:2})); b=$((16#${h:4:2}))
  # Single-quoted program: bash 3.2 brace-expands "{..., ...}" in nested quotes.
  awk -v r="$r" -v g="$g" -v b="$b" 'BEGIN {
    printf "{ \"Color Space\" : \"sRGB\", \"Red Component\" : %.4f, \"Green Component\" : %.4f, \"Blue Component\" : %.4f }", r/255, g/255, b/255
  }'
}

write_iterm2() { # current palette -> iTerm2 dynamic profile
  local dir="$HOME/Library/Application Support/iTerm2/DynamicProfiles" f i cv
  mkdir -p "$dir"
  f="$dir/jade-shell-$THEME.json"
  {
    printf '{\n  "Profiles" : [ {\n'
    printf '    "Name" : "jade-shell — %s",\n' "$THEME"
    printf '    "Cursor Color" : %s,\n' "$(iterm_rgb "$CUR")"
    printf '    "Cursor Text Color" : %s,\n' "$(iterm_rgb "$BGC")"
    printf '    "Background Color" : %s,\n' "$(iterm_rgb "$BGC")"
    printf '    "Foreground Color" : %s,\n' "$(iterm_rgb "$FGC")"
    printf '    "Link Color" : %s,\n' "$(iterm_rgb "$URL")"
    printf '    "Selected Text Color" : %s,\n' "$(iterm_rgb "$SELF")"
    printf '    "Selection Color" : %s,\n' "$(iterm_rgb "$SELBG")"
    for ((i = 0; i <= 15; i++)); do
      cv="C$i"
      printf '    "Ansi %d Color" : %s%s\n' "$i" "$(iterm_rgb "${!cv}")" \
        "$([[ $i -eq 15 ]] && printf '' || printf ',')"
    done
    printf '  } ]\n}\n'
  } > "$f"
  echo "==> Wrote iTerm2 dynamic profile: $f"
  echo "    iTerm2 picks it up automatically — Settings > Profiles >"
  echo "    Colors, preset \"jade-shell — $THEME\"."
}

# ---------- Self-install as `jsh` ----------
# `jsh` is a small launcher for this checkout, not a copy: container mode
# needs container/ and themes/, and a copy would go stale. Only installed
# when asked for with --install.
JADE_REPO="https://github.com/mehfuzh/jade-shell"
# User-writable install dir — never /usr/local/bin, so this works on
# corporate machines without sudo.
JADE_BIN_DIR="$HOME/.local/bin"

need_checkout() {
  [[ -f "$JADE_SCRIPT_DIR/jade.sh" && -f "$JADE_SCRIPT_DIR/container/Containerfile" ]] && return 0
  echo "jade-shell runs from its repo checkout (container/Containerfile not found)." >&2
  echo "  git clone $JADE_REPO && cd jade-shell && ./jade.sh" >&2
  return 1
}

install_jsh() {
  local dst="$JADE_BIN_DIR/jsh"
  need_checkout || return 1
  mkdir -p "$JADE_BIN_DIR"
  {
    echo '#!/usr/bin/env bash'
    echo '# [jade-shell] installed'
    printf 'exec bash %q "$@"\n' "$JADE_SCRIPT_DIR/jade.sh"
  } > "$dst"
  chmod +x "$dst"
  echo "==> Installed $dst (runs $JADE_SCRIPT_DIR/jade.sh)"
  case ":$PATH:" in
    *":$JADE_BIN_DIR:"*) ;;
    *) echo "    Add it to your PATH:  echo 'export PATH=\"\$HOME/.local/bin:\$PATH\"' >> ~/.zshrc" ;;
  esac
}

# ---------- Uninstall ----------
# Undoes what --install / apply_theme did: removes jsh and starship from
# ~/.local/bin, the starship hook from ~/.zshrc, starship.toml, and the
# kitty config jade.sh wrote. Never touches anything it didn't create.
uninstall_jsh() {
  local rc="$HOME/.zshrc" tmp
  echo "==> Uninstalling jade-shell"

  echo "--> Removing jsh"
  rm -f "$JADE_BIN_DIR/jsh"

  if [[ -n "$OUT_DIR" ]]; then
    :   # --out only cleans that folder, never the real Starship
  elif command -v starship >/dev/null 2>&1; then
    local sb
    sb="$(command -v starship)"
    if [[ "$sb" == "$JADE_BIN_DIR/starship" || "$sb" == /usr/local/bin/starship \
          || "$sb" == /opt/homebrew/bin/starship ]]; then
      if rm -f "$sb" 2>/dev/null && [[ ! -e "$sb" ]]; then
        echo "--> Removed starship ($sb)"
      else
        echo "--> starship at $sb could not be removed (root-owned?)"
        echo "    Leaving it. Remove it yourself with: sudo rm $sb"
      fi
    else
      echo "--> starship found at $sb — not ours, leaving it"
    fi
  else
    echo "--> starship not found"
  fi

  echo "--> Removing starship hook from ~/.zshrc"
  if [[ -f "$rc" ]] && grep -q 'starship init' "$rc"; then
    tmp="$(mktemp)"
    grep -v -e 'starship init' -e '^# Starship prompt$' "$rc" > "$tmp" || true
    # drop a trailing blank line left behind, if any
    printf '%s\n' "$(cat "$tmp")" > "$tmp"
    mv "$tmp" "$rc"
  else
    echo "    No starship hook in ~/.zshrc — skipping."
  fi

  echo "--> Removing starship.toml"
  rm -f "$HOME/.config/starship.toml"

  echo "--> Removing kitty config written by jade-shell"
  rm -f "$HOME/.config/kitty/current-theme.conf"
  rm -f "$HOME/.config/kitty/kitty.conf"

  echo "--> Removing iTerm2 dynamic profiles written by jade-shell"
  rm -f "$HOME/Library/Application Support/iTerm2/DynamicProfiles/"jade-shell-*.json

  echo "--> Removing copied theme manifests"
  rm -rf "$JADE_SHARE_DIR"
  # only rmdir if empty: never delete a kitty dir with user files in it
  rmdir "$HOME/.config/kitty" 2>/dev/null || true

  echo "==> Uninstalled. (kitty.app itself and Hack Nerd Font were left alone;"
  echo "    remove them with: brew uninstall --cask kitty && rm ~/Library/Fonts/HackNerd* )"
}

  # ---------- Retro welcome screen ----------
  # hex -> "r;g;b" for truecolor escapes
  jade_rgb() {
    local h="${1#\#}"
    echo "$((16#${h:0:2}));$((16#${h:2:2}));$((16#${h:4:2}))"
  }

  # ---------- Terminal music (macOS system sounds, non-blocking) ----------
    JADE_SOUND_PID=""
    sound() { # sound Tink Pop Funk ... — plays /System/Library/Sounds/<n>.aiff
      [[ -x /usr/bin/afplay ]] || return 0
      # Stop the still-playing previous sound so blips never stack up
      # (e.g. a lingering preview Tink under the apply jingle).
      if [[ -n "$JADE_SOUND_PID" ]]; then
        kill "$JADE_SOUND_PID" 2>/dev/null || true
        pkill -P "$JADE_SOUND_PID" 2>/dev/null || true
      fi
      local n
      (
        for n in "$@"; do
          afplay "/System/Library/Sounds/$n.aiff" 2>/dev/null || true
        done
      ) &
      JADE_SOUND_PID=$!
    }
        note_preview() { sound Tink; }  # little blip on each theme flip

  welcome() {
    # The JADE ascii wears the selected theme's colors (osaka-jade default).
    local saved_theme="$THEME"
    THEME="${THEME:-osaka-jade}"
    theme_palette
    THEME="$saved_theme"
    local green='' teal='' dim='' reset=''
    if [[ -t 1 ]]; then
      green=$'\033[38;5;2m'   # theme green (palette color2)
      teal=$'\033[38;5;6m'    # theme accent (palette color6)
      dim=$'\033[2m' reset=$'\033[0m'
    fi
  printf '%s\n' \
    "" \
    "${green}       ██╗ █████╗ ██████╗ ███████╗${reset}" \
    "${green}       ██║██╔══██╗██╔══██╗██╔════╝${reset}" \
    "${green}       ██║███████║██║  ██║█████╗${reset}" \
    "${green}  ██   ██║██╔══██║██║  ██║██╔══╝${reset}" \
    "${green}  ╚█████╔╝██║  ██║██████╔╝███████╗${reset}" \
    "${green}   ╚════╝ ╚═╝  ╚═╝╚═════╝ ╚══════╝${reset}" \
    "" \
    "  ${teal}▄▄ S H E L L ▄▄${reset}${dim}  terminal makeover system  v1.0${reset}" \
    "  ${dim}┌────────────────────────────────────────────┐${reset}" \
    "  ${dim}│${reset} ${teal}READY.${reset} kitty · starship · hack nerd font   ${dim}│${reset}" \
      "  ${dim}│${reset} 12 hand-tuned themes · signature OSAKA JADE ${dim}│${reset}" \
    "  ${dim}└────────────────────────────────────────────┘${reset}" \
    ""
}

# Live preview via OSC color escapes written straight to the terminal.
# Never preview through `kitty @`: without the remote-control socket it
# falls back to tty escape control and reads /dev/tty for the reply —
# stealing the picker's arrow keys. OSC 10/11/12 set fg/bg/cursor and
# OSC 4 sets colors 0-15; plain writes, no subprocess, no tty racing.
# Files are written once, on Enter, by apply_theme.
preview_colors() {
  theme_palette
  local esc=$'\033' i var seq=""
  seq+="${esc}]10;$FGC${esc}\\"
  seq+="${esc}]11;$BGC${esc}\\"
  seq+="${esc}]12;$CUR${esc}\\"
  for ((i = 0; i <= 15; i++)); do
    var="C$i"
    seq+="${esc}]4;$i;${!var}${esc}\\"
  done
  printf '%s' "$seq"
}

# Undo preview_colors: back to the terminal's own configured colors.
reset_colors() {
  if [[ -t 1 ]]; then printf '\033]104\033\\\033]110\033\\\033]111\033\\\033]112\033\\'; fi
}

# Arrow-key theme picker (falls back to numbers when stdin isn't a TTY)
pick_theme() {
  local n=${#THEME_LIST[@]} sel=0 i key rest c name label
  for ((i = 0; i < n; i++)); do
    if [[ "${THEME_LIST[i]}" == "osaka-jade" ]]; then sel=$i; fi
  done

  # When launched through a wrapper with piped stdin, take keys from the
  # real terminal so the arrow picker still works.
  if [[ ! -t 0 ]] && { exec </dev/tty; } 2>/dev/null; then
    :
  fi

  if [[ ! -t 0 || ! -t 1 ]]; then
    echo "Choose a theme:"
    for ((i = 0; i < n; i++)); do
      printf '  %d) %-18s %s\n' "$((i + 1))" "${THEME_LIST[i]}" "$(theme_desc "${THEME_LIST[i]}")"
    done
      REPLY=""
      if { exec 3</dev/tty; } 2>/dev/null; then
        IFS= read -r REPLY <&3 || REPLY=""
        exec 3<&- 2>/dev/null || true
      else
        IFS= read -r REPLY || REPLY=""
      fi
    if [[ "$REPLY" =~ ^[0-9]+$ ]] && (( REPLY >= 1 && REPLY <= n )); then
      THEME="${THEME_LIST[REPLY - 1]}"
      return
    fi
    # Empty reply / EOF: keep the default selection instead of failing.
    THEME="${THEME_LIST[sel]}"
    echo "No choice given — using default: $THEME"
    return
  fi

  # Raw-ish mode for the WHOLE picker, not just during each read: otherwise
  # keys pressed between reads land in canonical mode, get echoed as ^[[A
  # and stuck in the line buffer. Restore the tty on every exit path.
  local old_stty
  old_stty=$(stty -g 2>/dev/null) || old_stty=""
  stty -echo -icanon min 1 time 0 2>/dev/null || true
  tput civis 2>/dev/null || true
  cleanup_picker() {
    [[ -n "$old_stty" ]] && stty "$old_stty" 2>/dev/null
    tput cnorm 2>/dev/null || true
  }
    trap cleanup_picker EXIT
    # Banner in palette colors: OSC 4 recolors it live while you flip themes.
    welcome
    echo "Choose a theme (↑/↓ or j/k previews live · Enter applies · q cancels):"
  while :; do
    for ((i = 0; i < n; i++)); do
      name="${THEME_LIST[i]}"
      printf -v label '%-18s %s' "$name" "$(theme_desc "$name")"
      if (( i == sel )); then
        printf '\033[2K  \033[1;32m❯ %s\033[0m\n' "$label"
      else
        printf '\033[2K    %s\n' "$label"
      fi
    done
    IFS= read -rn1 key || { cleanup_picker; trap - EXIT; return 1; }
    if [[ "$key" == $'\x1b' ]]; then
      # Drain the rest of the escape sequence (ESC [ A or ESC O A, plus
      # parameter bytes like 1;5A). A bare Esc times out and stays Esc.
      # bash 3.2 has no fractional `read -t`, so use the tty's own
      # inter-byte timer (stty time is in deciseconds) instead.
      stty min 0 time 1 2>/dev/null || true
      while IFS= read -rn1 c; do
        key+="$c"
        [[ "$c" == [A-Za-z~] && "$c" != [OO] ]] && break
      done
      stty min 1 time 0 2>/dev/null || true
    fi
    case "$key" in
        $'\x1b[A'|$'\x1bOA'|$'\x1b[1;'*A|k)
          sel=$(( (sel - 1 + n) % n ))
          THEME="${THEME_LIST[sel]}"; preview_colors; note_preview ;;
        $'\x1b[B'|$'\x1bOB'|$'\x1b[1;'*B|j)
          sel=$(( (sel + 1) % n ))
          THEME="${THEME_LIST[sel]}"; preview_colors; note_preview ;;
      ''|$'\r'|$'\n')
        THEME="${THEME_LIST[sel]}"
        cleanup_picker; trap - EXIT
        return 0 ;;
      q|$'\x03'|$'\x1b')
        cleanup_picker; trap - EXIT
        THEME=""; reset_colors
        return 1 ;;
    esac
    printf '\033[%dA' "$n"
  done
}

    THEME="${THEME:-}"
    OFFLINE="${JADE_OFFLINE:-0}"
    GENERATE="${JADE_GENERATE:-0}"
    PORTABLE="${JADE_PORTABLE:-0}"
    OUT_DIR=""
    ACTION=""
    # Loop over ALL args: `case "$1"` alone would ignore a flag
    # that came after --theme (e.g. `jsh --theme jade --offline`).
    while [[ $# -gt 0 ]]; do
      case "$1" in
        --theme) THEME="${2:-}"; shift
          if [[ -z "$THEME" ]] || ! is_theme "$THEME"; then usage; exit 1; fi ;;
        --offline) OFFLINE=1 ;;           # also JADE_OFFLINE=1; no network at all
        --generate) GENERATE=1; OFFLINE=1 ;; # container mode: render files only, no installs
        --portable) PORTABLE=1 ;;            # the default; overrides --offline
        --out) OUT_DIR="${2:-}"; shift       # write files here instead of $HOME
          case "$OUT_DIR" in ""|-*) usage; exit 1 ;; esac ;;
        --install|-i) ACTION=install_jsh ;;     # run after parsing, so --out
        --uninstall|-u) ACTION=uninstall_jsh ;; # applies in any position
        *) usage; exit 1 ;;
      esac
      shift
    done

# --out: everything below writes to $HOME, so point it at the folder. Renders
# directly (no container, no live recolor, no .zshrc edit), so it works in any
# sandbox; add --portable to go through the container as well.
if [[ -n "$OUT_DIR" ]]; then
  mkdir -p "$OUT_DIR"
  OUT_DIR="$(cd "$OUT_DIR" && pwd)"
  export HOME="$OUT_DIR"
  JADE_BIN_DIR="$HOME/.local/bin"
  JADE_SHARE_DIR="$HOME/.local/share/jade"
  if [[ "$PORTABLE" != 1 ]]; then GENERATE=1; OFFLINE=1; fi
fi

if [[ -n "$ACTION" ]]; then "$ACTION"; exit; fi

# Container mode is the default. --offline and --generate render directly
# (--generate is what runs inside the container, so it must not nest).
if [[ "$OFFLINE" != 1 && "$GENERATE" != 1 ]]; then PORTABLE=1; fi

# Generating without a terminal: no picker, default theme.
if [[ "$GENERATE" == 1 && -z "$THEME" ]] && [[ ! -t 0 || ! -t 1 ]]; then THEME=osaka-jade; fi

# Container mode: the picker and the generator both run inside a container
# (Apple `container` CLI or Docker), then the finished plain config files
# are copied into $HOME with mkdir/cp only. Nothing is installed on the host.
# Needs the repo checkout (container/ + themes/).
if [[ "$PORTABLE" == 1 ]]; then
  need_checkout || exit 1

  PORT_RUNTIME=""
  if command -v container >/dev/null 2>&1; then
    # Same probe as scripts/container.sh: never sudo — the apiserver is
    # a per-user launchd agent.
    if ! container build --help >/dev/null 2>&1; then
      echo "==> Apple container services not running — starting them"
      container system start
    fi
    if container build --help >/dev/null 2>&1; then PORT_RUNTIME=container; fi
  fi
  if [[ -z "$PORT_RUNTIME" ]] && command -v docker >/dev/null 2>&1; then
    PORT_RUNTIME=docker
  fi
  if [[ -z "$PORT_RUNTIME" ]]; then
    echo "No container runtime found (need Apple 'container' or docker)" >&2
    exit 1
  fi

  # Fixed folder: the theme isn't known until it's picked in the container.
  # Emptied first so files from an earlier theme are never re-applied.
  OUT="$JADE_SCRIPT_DIR/dist/current"
  rm -rf "$OUT"; mkdir -p "$OUT"

  # A package made with `scripts/package.sh --image` ships a prebuilt image:
  # load that instead of building, which needs network.
  case "$(uname -m)" in x86_64|amd64) ARCH=amd64 ;; *) ARCH=arm64 ;; esac
  IMAGE_TAR="$JADE_SCRIPT_DIR/container/image-$ARCH.tar"
  if [[ -f "$IMAGE_TAR" ]]; then
    IMAGE="jade-shell:$ARCH"
    if ! "$PORT_RUNTIME" image inspect "$IMAGE" >/dev/null 2>&1; then
      echo "==> Loading prebuilt image with $PORT_RUNTIME (no network)"
      "$PORT_RUNTIME" image load -i "$IMAGE_TAR"
    fi
  else
    IMAGE=jade-shell
    echo "==> Building jade-shell image with $PORT_RUNTIME"
    (cd "$JADE_SCRIPT_DIR" && "$PORT_RUNTIME" build -t "$IMAGE" -f container/Containerfile .)
  fi

  # Run this checkout's code, not the copy baked into the image, so edits
  # apply without a rebuild.
  RUN_ARGS=(--rm --volume "$OUT:/out" --volume "$JADE_SCRIPT_DIR:/jade:ro")
  if [[ -n "$THEME" ]]; then
    echo "==> Generating theme '$THEME' inside the container"
  elif [[ -t 0 && -t 1 ]]; then
    RUN_ARGS+=(-i -t -e TERM=xterm-256color)
  else
    THEME=osaka-jade
    echo "==> No terminal for the picker — generating default theme '$THEME'"
  fi
  RC=0
  "$PORT_RUNTIME" run "${RUN_ARGS[@]}" \
    -e JADE_THEME="$THEME" \
    "$IMAGE" \
    bash -c '
      set -euo pipefail
      export HOME=/gen
      mkdir -p "$HOME"
      bash jade.sh ${JADE_THEME:+--theme "$JADE_THEME"} --generate
      cp -R "$HOME/.config" /out/
      cp -R "$HOME/Library" /out/
      mkdir -p /out/themes
      cp /jade/themes/*.json /out/themes/
    ' || RC=$?
  if [[ "$RC" != 0 ]]; then
    reset_colors
    # 3 = q in the picker, 130 = Ctrl-C
    if [[ "$RC" == 3 || "$RC" == 130 ]]; then echo "Cancelled — nothing changed."; exit 0; fi
    echo "Container run failed (exit $RC) — nothing changed." >&2
    exit "$RC"
  fi
  THEME="$(sed -n 's/^# \(.*\) theme for kitty$/\1/p' "$OUT/.config/kitty/current-theme.conf")"

  echo "==> Applying generated files (plain mkdir/cp — nothing installed)"
  mkdir -p "$HOME/.config/kitty"
  cp "$OUT/.config/kitty/kitty.conf" "$OUT/.config/kitty/current-theme.conf" "$HOME/.config/kitty/"
  cp "$OUT/.config/starship.toml" "$HOME/.config/"
  mkdir -p "$HOME/Library/Application Support/iTerm2/DynamicProfiles"
  cp "$OUT/Library/Application Support/iTerm2/DynamicProfiles/"*.json \
     "$HOME/Library/Application Support/iTerm2/DynamicProfiles/"
  mkdir -p "$HOME/.local/share/jade/themes"
  cp "$OUT/themes/"*.json "$HOME/.local/share/jade/themes/"
  if [[ -n "$OUT_DIR" ]]; then
    echo "==> Done ($THEME). Files are in $OUT_DIR"
    exit 0
  fi
  if command -v starship >/dev/null 2>&1; then
    if ! grep -q 'starship init' "$HOME/.zshrc" 2>/dev/null; then
      printf '\n# Starship prompt\neval "$(starship init zsh)"\n' >> "$HOME/.zshrc"
      echo "==> Starship hook added to ~/.zshrc"
    fi
  else
    echo "    Starship not installed — starship.toml is in place for when it is."
  fi
  # Recolor running kitty windows (kitty may append its pid to the socket).
  KITTY_BIN="$(command -v kitty || echo /Applications/kitty.app/Contents/MacOS/kitty)"
  if [[ -x "$KITTY_BIN" ]]; then
    for sock in /tmp/jade-kitty.sock*; do
      [[ -S "$sock" ]] || continue
      "$KITTY_BIN" @ --to "unix:$sock" set-colors --all --configured \
        "$HOME/.config/kitty/current-theme.conf" >/dev/null 2>&1 || true
    done
  fi
  echo "==> Done ($THEME). Reopen iTerm2 / restart kitty if the colors haven't changed."
  echo "    A copy of the plain config files is kept in $OUT"
  exit 0
fi

# Per-theme values: fg bg cursor url selfg selbg c0..c15 + starship colors
# Prefers a portable manifest (themes/<name>.json) over the embedded
# fallback palettes below — same variables either way, so every renderer
# (kitty.conf, starship.toml, iTerm2 JSON) is unchanged.
theme_palette() {
  local _td
  if _td="$(themes_dir "$THEME")"; then
    load_manifest "$_td/$THEME.json" && return 0
    echo "    Manifest for $THEME incomplete — using embedded palette." >&2
  fi
  case "$THEME" in
    github-dark)
      FGC=#e6edf3 BGC=#0d1117 CUR=#58a6ff URL=#58a6ff SELBG=#58a6ff SELF=#0d1117
      C0=#161b22 C8=#6e7681 C1=#ff7b72 C9=#ffa198 C2=#7ee787 C10=#b1f7b7
      C3=#ffa657 C11=#ffc8a3 C4=#58a6ff C12=#a5c8ff C5=#d2a8ff C13=#d9b8ff
      C6=#79c0ff C14=#b7e2ff C7=#e6edf3 C15=#f0f6fc
      SDIR=#58a6ff SOK=#7ee787 SERR=#f85149 SBR=#d2a8ff SGI=#ff7b72 STIME=#ffa657 ;;
    dracula)
      FGC=#f8f8f2 BGC=#282a36 CUR=#ff79c6 URL=#8be9fd SELBG=#44475a SELF=#f8f8f2
      C0=#21222c C8=#6272a4 C1=#ff5555 C9=#ff6e6e C2=#50fa7b C10=#69ff94
      C3=#f1fa8c C11=#ffffa5 C4=#bd93f9 C12=#caa9fa C5=#ff79c6 C13=#ff92df
      C6=#8be9fd C14=#9ffff6 C7=#f8f8f2 C15=#ffffff
      SDIR=#bd93f9 SOK=#50fa7b SERR=#ff5555 SBR=#ff79c6 SGI=#ff5555 STIME=#f1fa8c ;;
    gruvbox-dark)
      FGC=#ebdbb2 BGC=#282828 CUR=#fabd2f URL=#83a598 SELBG=#458588 SELF=#ebdbb2
      C0=#282828 C8=#928374 C1=#cc241d C9=#fb4934 C2=#98971a C10=#b8bb26
      C3=#d79921 C11=#fabd2f C4=#458588 C12=#83a598 C5=#b16286 C13=#d3869b
      C6=#689d6a C14=#8ec07c C7=#a89984 C15=#fbf1c7
      SDIR=#83a598 SOK=#98971a SERR=#cc241d SBR=#d3869b SGI=#fb4934 STIME=#fabd2f ;;
    tokyo-night)
      FGC=#c0caf5 BGC=#1a1b26 CUR=#c0caf5 URL=#7dcfff SELBG=#33467c SELF=#c0caf5
      C0=#15161e C8=#414868 C1=#f7768e C9=#ff7a93 C2=#9ece6a C10=#b9f7c7
      C3=#e0af68 C11=#ffc8a3 C4=#7aa2f7 C12=#a5c8ff C5=#bb9af7 C13=#d9b8ff
      C6=#89ddff C14=#b7e2ff C7=#c0caf5 C15=#f0f6fc
      SDIR=#7aa2f7 SOK=#9ece6a SERR=#f7768e SBR=#bb9af7 SGI=#f7768e STIME=#e0af68 ;;
      catppuccin-latte)  # actual Catppuccin Latte (light)
        FGC=#4c4f69 BGC=#eff1f5 CUR=#dc8a78 URL=#1e66f5 SELBG=#bcc0cc SELF=#4c4f69
        C0=#e6e9ef C8=#8c8fa1 C1=#d20f39 C9=#d20f39 C2=#40a02b C10=#40a02b
        C3=#df8e1d C11=#df8e1d C4=#1e66f5 C12=#1e66f5 C5=#8839ef C13=#8839ef
        C6=#179299 C14=#179299 C7=#4c4f69 C15=#6c6f85
        SDIR=#1e66f5 SOK=#40a02b SERR=#d20f39 SBR=#8839ef SGI=#d20f39 STIME=#df8e1d ;;
    catppuccin-frappe)
      FGC=#d9dbbe BGC=#11111b CUR=#f5e0dc URL=#a6e3a1 SELBG=#81849c SELF=#d9dbbe
      C0=#11111b C8=#81849c C1=#f38ba8 C9=#f38ba8 C2=#a6e3a1 C10=#a6e3a1
      C3=#f9e2af C11=#f9e2af C4=#89b4fa C12=#89b4fa C5=#f5c2e7 C13=#f5c2e7
      C6=#94e2d5 C14=#94e2d5 C7=#bac2de C15=#a6adc8
      SDIR=#89b4fa SOK=#a6e3a1 SERR=#f38ba8 SBR=#f5c2e7 SGI=#fab387 STIME=#f9e2af ;;
    catppuccin-macchiato)
      FGC=#d9dbbe BGC=#1e1e2e CUR=#f5e0dc URL=#a6e3a1 SELBG=#81849c SELF=#d9dbbe
      C0=#1e1e2e C8=#81849c C1=#f38ba8 C9=#f38ba8 C2=#a6e3a1 C10=#a6e3a1
      C3=#f9e2af C11=#f9e2af C4=#89b4fa C12=#89b4fa C5=#f5c2e7 C13=#f5c2e7
      C6=#94e2d5 C14=#94e2d5 C7=#bac2de C15=#a6adc8
      SDIR=#89b4fa SOK=#a6e3a1 SERR=#f38ba8 SBR=#f5c2e7 SGI=#fab387 STIME=#f9e2af ;;
    catppuccin-mocha)
      FGC=#cdd6f4 BGC=#1e1e2e CUR=#f5e0dc URL=#89b4fa SELBG=#585b70 SELF=#cdd6f4
      C0=#45475a C8=#585b70 C1=#f38ba8 C9=#f38ba8 C2=#a6e3a1 C10=#a6e3a1
      C3=#f9e2af C11=#f9e2af C4=#89b4fa C12=#89b4fa C5=#f5c2e7 C13=#f5c2e7
      C6=#94e2d5 C14=#94e2d5 C7=#bac2de C15=#a6adc8
      SDIR=#89b4fa SOK=#a6e3a1 SERR=#f38ba8 SBR=#f5c2e7 SGI=#fab387 STIME=#f9e2af ;;
    osaka)  # Tokyo Night Osaka
      FGC=#c0caf5 BGC=#1a233b CUR=#c0caf5 URL=#7dcfff SELBG=#28345a SELF=#c0caf5
      C0=#16161e C8=#414868 C1=#f7768e C9=#ff7a93 C2=#9ece6a C10=#b9f7c7
      C3=#e0af68 C11=#ffc8a3 C4=#7aa2f7 C12=#a5c8ff C5=#bb9af7 C13=#d9b8ff
      C6=#89ddff C14=#b7e2ff C7=#c0caf5 C15=#f0f6fc
      SDIR=#7aa2f7 SOK=#9ece6a SERR=#f7768e SBR=#bb9af7 SGI=#f7768e STIME=#e0af68 ;;
    jade)  # jade-inspired green palette
      FGC=#d6e5d0 BGC=#1b1f1a CUR=#a7d0a0 URL=#8fbf7f SELBG=#374d33 SELF=#1b1f1a
      C0=#222c20 C8=#6b7d66 C1=#cf6a6a C9=#ff8f8f C2=#a7d0a0 C10=#c2e8bc
      C3=#d9b36c C11=#f0cd8a C4=#7ba8c9 C12=#a5cee8 C5=#b48ead C13=#d0b3e0
      C6=#8fbf7f C14=#b3e0a7 C7=#d6e5d0 C15=#f2f7ef
      SDIR=#7ba8c9 SOK=#a7d0a0 SERR=#cf6a6a SBR=#b48ead SGI=#cf6a6a STIME=#d9b36c ;;
    osaka-jade)  # Osaka Jade (craftzdog / Omarchy palette)
      FGC=#c1c497 BGC=#111c18 CUR=#d7c995 URL=#2dd5b7 SELBG=#23372b SELF=#f6f5dd
      C0=#23372b C8=#53685b C1=#ff5345 C9=#db9f9c C2=#549e6a C10=#63b07a
      C3=#459451 C11=#e5c736 C4=#509475 C12=#acd4cf C5=#d2689c C13=#75bbb3
        C6=#2dd5b7 C14=#8cd3cb C7=#f6f5dd C15=#9eebb3
        SDIR=#509475 SOK=#549e6a SERR=#ff5345 SBR=#d2689c SGI=#ff5345 STIME=#e5c736 ;;
      retropc)  # RetroPC (Omarchy amber phosphor CRT)
        FGC=#ffb000 BGC=#0a0a08 CUR=#ffcc00 URL=#cc9900 SELBG=#2a1f00 SELF=#ffcc00
        C0=#2a1f00 C8=#805500 C1=#ff8800 C9=#ffaa00 C2=#ffcc00 C10=#ffcc00
        C3=#ffd700 C11=#ffdd00 C4=#cc9900 C12=#ffbb00 C5=#ff9900 C13=#ffaa00
          C6=#cc9900 C14=#ffb000 C7=#d4aa00 C15=#ffcc00
          SDIR=#cc9900 SOK=#ffcc00 SERR=#ff8800 SBR=#d4aa00 SGI=#ff8800 STIME=#ffd700 ;;
      esac
}

  hex2rgb() { # #rrggbb -> r,g,b (starship style strings)
    local h="${1#\#}" r g b
    r=$((16#${h:0:2})); g=$((16#${h:2:2})); b=$((16#${h:4:2}))
    echo "$r,$g,$b"
  }

  # The picker draws its own banner; here the palette and helpers are defined.
  [[ -z "$THEME" ]] || welcome

# Starship is NEVER installed by jade-shell — no brew, no downloads.
# It's used only if it's already on the machine; otherwise the stock
# zsh prompt stays and the theme still applies to kitty/iTerm2.
if command -v starship >/dev/null 2>&1 || [ -x "$JADE_BIN_DIR/starship" ]; then
  HAS_STARSHIP=1
else
  echo "==> Starship not installed — skipping (never installed by jade-shell)."
  HAS_STARSHIP=0
fi
if [[ "$HAS_STARSHIP" == 1 ]]; then
  # starship init below needs it on PATH in this very script run
  case ":$PATH:" in *":$JADE_BIN_DIR:"*) ;; *) PATH="$JADE_BIN_DIR:$PATH" ;; esac
fi

SHELL_RC="$HOME/.zshrc"
if [[ "$GENERATE" == 1 ]]; then
  :   # files only — never edit a shell rc
elif [[ "$HAS_STARSHIP" == 1 ]]; then
  if ! grep -q 'starship init' "$SHELL_RC" 2>/dev/null; then
    printf '\n# Starship prompt\neval "$(starship init zsh)"\n' >> "$SHELL_RC"
  fi
else
  echo "    Starship unavailable — leaving ~/.zshrc untouched (no hook)."
fi

  apply_theme() {
  echo "==> Applying theme: $THEME"
theme_palette

echo "==> Writing kitty config ($THEME)"
KITTY_DIR="$HOME/.config/kitty"
mkdir -p "$KITTY_DIR"

cat > "$KITTY_DIR/kitty.conf" <<CONF
# kitty configuration — $THEME
font_family      Hack Nerd Font
bold_font         auto
italic_font       auto
bold_italic_font  auto
font_size         13.0

window_padding_width    12
cursor_shape            beam
cursor_beam_unfocused   hollow
scrollback_lines        10000
enable_audio_bell       no
copy_on_select          yes
confirm_os_window_close 0
# Keep the native macOS titlebar so the window has a proper drag handle
hide_window_decorations no
macos_titlebar_color    background
macos_show_window_title_in window

# Let jade.sh live-sync theme colors into running kitty windows
allow_remote_control    yes
listen_on               unix:/tmp/jade-kitty.sock

include current-theme.conf
CONF

cat > "$KITTY_DIR/current-theme.conf" <<THEMECONF
# $THEME theme for kitty
foreground           $FGC
background           $BGC
selection_foreground $SELF
selection_background $SELBG
cursor               $CUR
url_color            $URL

color0  $C0
color8  $C8
color1  $C1
color9  $C9
color2  $C2
color10 $C10
color3  $C3
color11 $C11
color4  $C4
color12 $C12
color5  $C5
color13 $C13
color6  $C6
color14 $C14
color7  $C7
color15 $C15
THEMECONF

write_iterm2

if [[ "$HAS_STARSHIP" == 0 && "$GENERATE" != 1 ]]; then
  echo "==> Skipping Starship config (no Starship) ($THEME)"
else
mkdir -p "$HOME/.config"
echo "==> Writing Starship config ($THEME)"
cat > "$HOME/.config/starship.toml" <<TOML
# $THEME Starship theme
format = """
\$directory\$git_branch\$git_status\$nodejs\$python\$rust\$golang\$cmd_duration
\$character"""

[character]
success_symbol = "[❯](bold $(hex2rgb "$SOK"))"
error_symbol   = "[❯](bold $(hex2rgb "$SERR"))"

[directory]
style = "bold $(hex2rgb "$SDIR")"
read_only = " 🔒"
truncation_length = 3

[git_branch]
symbol = "🌱 "
style = "bold $(hex2rgb "$SBR")"

[git_status]
style = "bold $(hex2rgb "$SGI")"

[nodejs]
symbol = "⬢ "
style = "$(hex2rgb "$SOK")"

[python]
symbol = "🐍 "
style = "bold $(hex2rgb "$SGI")"

[rust]
symbol = "🦀 "
style = "bold $(hex2rgb "$STIME")"

[golang]
symbol = "🐹 "
style = "bold $(hex2rgb "$SDIR")"

[cmd_duration]
min_time = 2000
format = "took [\$duration](bold $(hex2rgb "$STIME")) "

[line_break]
disabled = true
TOML
fi

if [[ "$GENERATE" == 1 ]]; then
  echo "==> Generated ($THEME)${OUT_DIR:+ in $OUT_DIR}"
  return 0
fi

echo "==> Syncing to running kitty"
KITTY_BIN=""
if command -v kitty >/dev/null 2>&1; then
  KITTY_BIN="$(command -v kitty)"
elif [[ -x /Applications/kitty.app/Contents/MacOS/kitty ]]; then
  KITTY_BIN=/Applications/kitty.app/Contents/MacOS/kitty
fi

if pgrep -x kitty >/dev/null 2>&1 && [[ -n "$KITTY_BIN" ]]; then
  COLOR_ARGS=(
    "foreground=$FGC" "background=$BGC" "cursor=$CUR" "url_color=$URL"
    "selection_foreground=$SELF" "selection_background=$SELBG"
    "color0=$C0"  "color1=$C1"  "color2=$C2"  "color3=$C3"
    "color4=$C4"  "color5=$C5"  "color6=$C6"  "color7=$C7"
    "color8=$C8"  "color9=$C9"  "color10=$C10" "color11=$C11"
    "color12=$C12" "color13=$C13" "color14=$C14" "color15=$C15"
  )
  if "$KITTY_BIN" @ --to unix:/tmp/jade-kitty.sock set-colors --all --configured "${COLOR_ARGS[@]}" >/dev/null 2>&1 \
    || "$KITTY_BIN" @ set-colors --all --configured "${COLOR_ARGS[@]}" >/dev/null 2>&1; then
    echo "Theme synced live to all running kitty windows. ✨"
  else
    echo "kitty is running but remote control isn't active yet."
    echo "Reload once with ctrl+shift+f5 — after that, re-runs apply live."
  fi
else
  echo "kitty isn't running — the theme applies on next launch."
fi

    echo "==> Applied ($THEME) — kitty, Starship, zsh hook all up to date."
  }

if [[ -z "$THEME" ]]; then
  if ! pick_theme; then
    # Exit 3 tells the host side of container mode to apply nothing.
    if [[ "$GENERATE" == 1 && -z "$OUT_DIR" ]]; then exit 3; fi
    echo "Cancelled — nothing changed."
    exit 0
  fi
  welcome   # re-draw the JADE ascii in the theme you just picked
fi
apply_theme
