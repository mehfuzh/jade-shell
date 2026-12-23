<p align="center">
  <img src="docs/logo.svg" alt="jade-shell" width="470">
</p>

<p align="center">
    A one-command terminal makeover — <b>kitty</b> · <b>Starship</b> · <b>Hack Nerd Font</b><br>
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

`cargo jade` opens a theme picker, installs what's missing, and writes your
terminal config:

1. Pick a theme — ↑/↓ previews it live in your terminal. Press `q` to cancel
   without changing anything.
2. Install what isn't there yet: Hack Nerd Font (bundled in this repo),
   Starship (with `cargo install`) and kitty (with Homebrew, on macOS)
3. Write `~/.config/kitty/kitty.conf` + `current-theme.conf`,
   `~/.config/starship.toml` and an iTerm2 dynamic profile
4. Start Starship from `~/.zshrc`, unless it already does
5. Recolor kitty windows that are already open

It replaces an existing `kitty.conf` and `starship.toml`, so back them up first
if you've edited them.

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

- [Rust](https://rustup.rs) 1.88 or newer to build jade-shell. Installing
  Starship 1.28.1 needs Rust 1.95.
- macOS or Linux. On Linux, install [kitty](https://sw.kovidgoyal.net/kitty/binary/)
  yourself.
- Homebrew, only if you want kitty installed for you
- No containers and no sudo

## Usage

```bash
git clone https://github.com/mehfuzh/jade-shell && cd jade-shell

cargo jade                            # interactive picker
cargo jade --theme osaka-jade         # skip the picker
cargo jade --theme jade --out out     # write the files to ./out, install nothing
cargo jade --offline                  # no network: installs only the bundled font
cargo setup                           # install the font and packages, no theme
cargo install --path . --locked       # optional: add a `jsh` command
```

`jsh` takes the same options as `cargo jade`. Without a terminal (scripts, CI)
and without `--theme`, it uses `osaka-jade`.

## Fonts and packages

They're listed in [`Cargo.toml`](Cargo.toml) under `[package.metadata.jade]`:

```toml
[[package.metadata.jade.packages]]
command = "starship"    # skipped if this command exists
cargo = "starship"      # installed with `cargo install --locked`
version = "1.28.1"
```

Use `brew-cask` instead of `cargo` and `version` for a macOS app. The font is
`assets/fonts/Hack.tar.xz`, compiled into the binary. The `cargo jade` and
`cargo setup` shortcuts are defined in `.cargo/config.toml`.

jade-shell records what it installs in `~/.local/share/jade/installed`, so
uninstalling never removes a font or a Starship you already had.

## Theme manifests

Each theme is one JSON file, `themes/<name>.json`, compiled into the binary.
It's the only place a theme's colors are defined, and kitty, Starship and iTerm2
configs are all generated from it.

Keys: `name`, `description`, `background`, `foreground`, `cursor`,
`selection_background`, `selection_foreground`, `url`, `ansi` (16 hex colors,
indices 0–15), and `starship`: `dir`, `ok`, `err`, `branch`, `git`, `duration`.
All are required.

To add a theme, create the file and add its name to `MANIFESTS` in
`src/theme.rs`.

## Development

```bash
cargo test    # uses throwaway home folders; installs nothing
```

`scripts/package.sh` builds `dist/jade-shell.zip`, which includes the crates
jade-shell depends on. It builds and tests without network on any machine that
has Rust. Coding agents should also read [AGENTS.md](AGENTS.md).

## Uninstall

```bash
cargo jade --uninstall
```

This removes the config files, the `~/.zshrc` hook, and the font and Starship if
jade-shell installed them. kitty stays. If you added the `jsh` command, also run
`cargo uninstall jade-shell`.

## License

MIT — see [LICENSE](LICENSE). Hack Nerd Font has its own license, included in
`assets/fonts/Hack.tar.xz`.
