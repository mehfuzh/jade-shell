<p align="center">
  <img src="docs/logo.svg" alt="jade-shell" width="470">
</p>

<p align="center">
    A one-script macOS terminal makeover — <b>kitty</b> · <b>Starship</b> · <b>Hack Nerd Font</b><br>
    12 hand-tuned themes, including the signature <b>Osaka Jade</b>.
</p>

<p align="center">
  <a href="#themes">Themes</a> ·
  <a href="#usage">Usage</a> ·
  <a href="#requirements">Requirements</a> ·
  <a href="LICENSE">MIT</a>
</p>

---

![jade-shell — kitty with the osaka-jade theme](docs/screenshot.png?v=5)

## What it does

Running `./jade.sh` greets you with a retro ASCII welcome screen drawn in the
selected theme's colors (with a little macOS sound jingle when a theme lands),
then:

1. Install **kitty** (via Homebrew cask) if missing
2. Use the **Starship** prompt if it's already installed (jade-shell never installs it)
3. Install **Hack Nerd Font** into `~/Library/Fonts` if missing
4. Write `~/.config/kitty/kitty.conf` + `current-theme.conf` in your chosen theme
5. Write a matching `~/.config/starship.toml` (prompt colors follow the theme)
6. Hook Starship into `~/.zshrc` (idempotent — safe to re-run)

Everything is skipped if already installed, so re-running with a different `--theme` just re-skins your terminal.

## Themes

|   | Theme | Vibe |
|---|-------|------|
| ⚫ | `github-dark` | GitHub's dark palette |
| 🟣 | `dracula` | Classic purple/pink |
| 🟤 | `gruvbox-dark` | Warm retro groove |
| 🔵 | `tokyo-night` | Cool neon blues |
| 🌸 | `catppuccin-latte` | Light pastel |
| ☕ | `catppuccin-frappe` | Muted mocha |
| 🍵 | `catppuccin-macchiato` | Balanced latte |
| 🌑 | `catppuccin-mocha` | Deep dark roast |
| 🌃 | `osaka` | Tokyo Night Osaka |
| 🟢 | `jade` | Calm greens |
 | ⭐ | `osaka-jade` | craftzdog / Omarchy Osaka Jade |
 | 📺 | `retropc` | Omarchy RetroPC amber phosphor |

## Requirements

- macOS with [Homebrew](https://brew.sh)
- No sudo needed: kitty goes through Homebrew (`/opt/homebrew`, user-writable), Starship and `jsh` land in `~/.local/bin`, fonts in `~/Library/Fonts` — nothing is written to `/usr/local/bin`.
- **bash ≥ 4** (the script uses `declare -A`; macOS ships bash 3.2). Install with `brew install bash` — Homebrew's bash lives at `/opt/homebrew/bin/bash`.

## Usage

```bash
# One-shot, curl-style — previews live, applies, and installs itself as `jsh`
curl -fsSL https://raw.githubusercontent.com/mehfuzh/jade-shell/main/jade.sh | bash

# …then just run it any time
jsh              # interactive picker (↑/↓ previews live, Enter applies)
jsh --theme osaka-jade
```

`jsh` lands in `~/.local/bin` (add it to PATH if needed:
`echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc`).
You can also run the script directly without installing:
`/opt/homebrew/bin/bash ./jade.sh`, or `./jade.sh --install` to just install `jsh`.

Starship is never installed — not even attempted. If it's already on your
machine, jade-shell themes it and hooks it into `~/.zshrc`; if not, the
stock zsh prompt stays, `~/.zshrc` is left untouched, and kitty + themes
work fine. Install it yourself (e.g. `brew install starship`) and re-run
if you want it.

On a locked-down enterprise machine where Homebrew, GitHub downloads, and
starship.rs are all blocked, run with `--offline` (or `JADE_OFFLINE=1`): no
network installs are attempted at all — kitty, Starship, and the font are
skipped, and the theme config files are still written so they apply whenever
those tools exist.

## Portable theme manifests

Themes live as small JSON manifests in `themes/<name>.json`, so a theme
isn't tied to kitty — jade.sh renders the same manifest into
`kitty.conf`/`current-theme.conf`, `starship.toml`, and an iTerm2 dynamic
profile (`~/Library/Application Support/iTerm2/DynamicProfiles/`, which
iTerm2 loads automatically as the color preset `jade-shell — <theme>`).
Manifests are parsed with plain `sed` (no `jq` needed). If a manifest is
missing or incomplete, jade.sh falls back to its built-in palettes, so
`--theme`, `--offline`, and the picker behave exactly as before.

Standard keys: `name`, `description`, `background`, `foreground`,
`cursor`, `selection_background`, `selection_foreground`, `url`, `ansi`
(16 hex colors, indices 0–15), and `starship`: `dir`, `ok`, `err`,
`branch`, `git`, `duration`. See `themes/osaka-jade.json` for the
reference example.

## Containerized

`jade.sh` is containerizable for a clean, throwaway smoke test — Apple's
Containerization CLI if you have it, Docker otherwise:

```bash
scripts/container.sh            # builds container/Containerfile and runs the test
```

The image (`container/Containerfile`, `debian:bookworm-slim`) copies in
`jade.sh` + `themes/` and runs `scripts/container-test.sh` against a
throwaway `HOME=/root`: it applies `osaka-jade` and the embedded-palette
fallback with `--offline` (no network, no kitty/Starship/font installs) and
asserts the written kitty config, the iTerm2 dynamic profile, the shipped
manifests, and the installed `jsh` — failing the build if anything's off.
Works with `container build/run` and `docker build/run` alike.

### Corporate machines: generate theme files entirely in a container

Can't install software or write to any `bin` folder? One command does the
whole thing — generate inside the container, then apply the plain config
files (no kitty, no Starship, no font, no `jsh` installed on the host):

```bash
./jade.sh --portable --theme osaka-jade
```

That's the only command — there is no second step. `--portable` builds
the same image, runs `jade.sh --theme <theme> --generate` inside it
(headless: implies `--offline`, always renders `starship.toml` even
without Starship present, never installs `jsh`), and copies the finished
files straight into your home with plain `mkdir`/`cp`:
`~/.config/kitty/kitty.conf` + `current-theme.conf`,
`~/.config/starship.toml`, the iTerm2 dynamic profile in
`~/Library/Application Support/iTerm2/DynamicProfiles/`, and the theme
manifests in `~/.local/share/jade/themes/`. Nothing is installed on the
host. A copy of the files stays in `dist/<theme>/` — plain config files
you can carry to another machine by hand if you ever need to.

Changed your mind? `jsh --uninstall` removes `jsh`, starship, the `~/.zshrc`
hook, `starship.toml`, the kitty config, the iTerm2 dynamic profiles, and
the copied manifests (kitty.app and the font stay).

Then launch kitty:

```bash
open -a kitty
```

Already inside kitty? The theme is synced live to all running kitty windows —
no restart needed, and the picker stays open so you can flip through themes
until you press `q`. (On the very first run, reload once with `ctrl+shift+f5`
to activate remote control; after that every selection applies instantly.)

## License

MIT — see [LICENSE](LICENSE).
