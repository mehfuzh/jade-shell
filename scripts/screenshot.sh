#!/usr/bin/env bash
# Regenerate docs/screenshot.png: a real capture of kitty running the
# jade-shell theme picker with the osaka-jade theme applied.
set -euo pipefail
cd "$(dirname "$0")/.."

# 1. Apply the signature theme (idempotent)
/opt/homebrew/bin/bash ./jade-shell --theme osaka-jade

# 2. Close any picker windows left over from previous runs
pkill -f 'kitty .*--title jade-shell' 2>/dev/null || true
sleep 1

# 3. Open a fresh kitty window showing the interactive picker.
#    remember_window_size=no is required, otherwise kitty ignores the
#    initial_window_* overrides and restores the last window frame.
open -na kitty --args --directory "$PWD" --title jade-shell \
  --override remember_window_size=no \
  --override initial_window_width=120c --override initial_window_height=34c \
  /opt/homebrew/bin/bash ./jade-shell
sleep 3

# 4. Capture just that kitty window (no shadow, no sound)
WID="$(swift scripts/kitty-window-id.swift jade-shell)"
screencapture -x -o -l"$WID" docs/screenshot.png
echo "Saved docs/screenshot.png (kitty window $WID)"

# 5. Close the picker window (q quits the picker)
osascript -e 'tell application "kitty" to activate' \
  -e 'delay 0.5' \
  -e 'tell application "System Events" to keystroke "q"' 2>/dev/null || true
