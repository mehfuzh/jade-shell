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

Running `./jade.sh` builds a small container image, opens the theme picker
inside it, and copies the finished config files into your home folder:

1. Build the `jade-shell` image (cached after the first run)
2. Show the interactive picker in the container — ↑/↓ previews live in your terminal
3. Generate the config files for the theme you pick, still in the container
4. Copy them into place: `~/.config/kitty/kitty.conf` + `current-theme.conf`,
   `~/.config/starship.toml`, the iTerm2 dynamic profile, and the theme manifests
5. Hook Starship into `~/.zshrc` if Starship is already on your machine

No terminal software is installed on your Mac: no kitty, no Starship, no
font. Press `q` in the picker to cancel without changing any files.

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

- macOS with Apple's [`container`](https://github.com/apple/container) CLI, or Docker
- Network access for the first image build (Debian base image and packages)
- For the full look, install these yourself: [kitty](https://sw.kovidgoyal.net/kitty/)
  (or iTerm2), Hack Nerd Font, and optionally Starship
- No sudo needed, and macOS's stock bash 3.2 is fine

## Usage

```bash
git clone https://github.com/mehfuzh/jade-shell && cd jade-shell

./jade.sh                        # interactive picker (↑/↓ previews live, Enter applies, q cancels)
./jade.sh --theme osaka-jade     # skip the picker
./jade.sh --install              # optional: add a `jsh` command that runs this checkout
```

Run it from a checkout: `curl | bash` no longer works, because the image is
built from the repo's `container/` and `themes/` folders. `jsh` is a small
launcher in `~/.local/bin` that points at your checkout, so keep the checkout
where it is (or re-run `--install` after moving it).

Without a terminal (scripts, CI) and without `--theme`, it uses `osaka-jade`.

No container runtime? `./jade.sh --offline` (or `JADE_OFFLINE=1`) renders the
same files directly on your Mac. It also installs nothing and uses no network.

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

## How the container is used

The image (`container/Containerfile`, `debian:bookworm-slim`) contains
`jade.sh` + `themes/`. `./jade.sh` prefers Apple's `container` CLI (starting
its services if needed) and falls back to Docker. Inside the container it runs
`jade.sh --generate`, which shows the picker and renders the files; the host
side only copies the results with `mkdir`/`cp`. A copy stays in
`dist/current/` — plain config files you can carry to another machine.

`--portable` is still accepted; it's now the default.

The smoke test runs during every uncached image build. To run it on its own:

```bash
scripts/container.sh
```

## Sandboxes and offline use

`scripts/package.sh` builds `dist/jade-shell.zip`, a self-contained copy for
sandboxes and coding agents. It needs no container and no network:

```bash
unzip jade-shell.zip && cd jade-shell
HOME="$PWD/out" bash jade.sh --theme dracula --generate   # files land in out/
bash scripts/test.sh                                      # smoke test
```

See [AGENTS.md](AGENTS.md) for the details.

## Uninstall

Changed your mind? `./jade.sh --uninstall` removes `jsh`, starship, the `~/.zshrc`
hook, `starship.toml`, the kitty config, the iTerm2 dynamic profiles, and
the copied manifests (kitty.app and the font stay).

Then launch kitty:

```bash
open -a kitty
```

Already inside kitty? Running kitty windows are recolored when you press
Enter. (On the very first run, restart kitty once to activate remote control.)

## License

MIT — see [LICENSE](LICENSE).
