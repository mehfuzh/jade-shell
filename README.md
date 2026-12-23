<p align="center">
  <img src="docs/logo.svg" alt="jsh" width="470">
</p>

<p align="center">
    One command to theme the terminal you already use — colors, prompt and font.<br>
    12 hand-tuned themes, including the signature <b>Osaka Jade</b>.
</p>

<p align="center">
  <a href="#themes">Themes</a> ·
  <a href="#usage">Usage</a> ·
  <a href="#terminal-support">Terminal support</a> ·
  <a href="#requirements">Requirements</a> ·
  <a href="LICENSE">MIT</a>
</p>

---

![jsh — kitty with the osaka-jade theme](docs/screenshot.png?v=5)

## What it does

`cargo jsh` opens a theme picker and applies your choice to your terminal. It
doesn't need a particular terminal, and it never uses the network.

1. Pick a theme — ↑/↓ previews it live. Press `q` to cancel without changing
   anything.
2. **Colors:** new windows load the theme's colors from your shell startup file.
   The current window changes right away.
3. **Prompt:** zsh and bash get a prompt in the theme's colors, with the folder,
   git status and the time slow commands took. If you have
   [Starship](https://starship.rs), jsh themes and starts that instead.
4. **Font:** Hack Nerd Font is bundled and installed if it's missing. Select it
   in your terminal's settings; a program can't do that for you.
5. **kitty and iTerm2:** if you have them, they also get a native config.

It replaces your current prompt. If you have kitty or Starship, it also replaces
`kitty.conf` or `starship.toml`, so back those up first if you've edited them.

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

- macOS or Linux, with zsh or bash
- [Rust](https://rustup.rs) 1.88 or newer to build jsh. The first build from a
  git checkout downloads a few crates; after that, no network is needed.
- `tar` and `xz`, to unpack the font (macOS has both)

## Usage

```bash
git clone https://github.com/mehfuzh/jsh && cd jsh

cargo jsh                             # interactive picker
cargo jsh --theme osaka-jade          # skip the picker
cargo jsh --theme jade --out out      # write every file to ./out, install nothing
cargo setup                           # only install the font
cargo install --path . --locked       # optional: add a `jsh` command
```

`jsh` takes the same options as `cargo jsh`. Without a terminal (scripts, CI)
and without `--theme`, it uses `osaka-jade`.

Other windows that are already open keep their old colors until you start a new
shell in them, or run `sh ~/.config/jsh/colors.sh`. kitty windows change at once
if they were started with jsh's config.

## Terminal support

jsh sets colors with standard escape codes (OSC 4, 10, 11 and 12).

| Terminal | Colors |
|---|---|
| Ghostty | Yes, [documented](https://ghostty.org/docs/vt/osc/4) |
| WezTerm | Yes, [documented](https://wezterm.org/escape-sequences.html) |
| VS Code | Should work: its terminal engine, xterm.js, [supports the codes](https://xtermjs.org/docs/api/vtfeatures/) |
| kitty | Yes, through its own config file |
| iTerm2 | Choose the profile `jsh — <theme>` in Settings > Profiles |
| Apple Terminal, GNOME Terminal, Konsole, Alacritty, Windows Terminal, Warp, tmux | Not confirmed yet. Run the picker: if the colors change as you move, it works |
| Linux text console | No. The prompt works, with the console's own colors |

The prompt uses the terminal's 16 colors, so it works even where the color codes
don't.

| Shell | Colors | Prompt |
|---|---|---|
| zsh | Yes | Yes |
| bash 4.4 or newer | Yes | Yes |
| bash 3.2 (included with macOS) | Yes | Yes, without the time commands took |
| fish and others | Run `sh ~/.config/jsh/colors.sh` in each window | No |

### Prompt symbols

`+` staged · `!` changed · `?` untracked · `=` conflict · `⇡` ahead · `⇣` behind.
The `❯` changes color when the last command failed.

## Files

| File | Purpose |
|---|---|
| `~/.config/jsh/colors.sh` | Sets the colors |
| `~/.config/jsh/init.zsh` or `init.bash` | Loads the colors and the prompt |
| `~/.zshrc`, or for bash `~/.bashrc` (Linux) or `~/.bash_profile` (macOS) | One added block that loads the file above |
| `~/.config/starship.toml` | Only if you have Starship |
| `~/.config/kitty/` | Only if you have kitty |
| iTerm2 dynamic profile | Only if you have iTerm2 |

On macOS, bash uses `~/.bash_login` or `~/.profile` instead if you have one of
those and no `~/.bash_profile`.

## Theme manifests

Each theme is one JSON file, `themes/<name>.json`, compiled into the binary.
It's the only place a theme's colors are defined; every config is generated from
it. The built-in prompt uses the closest of the 16 `ansi` colors to each
`starship` color.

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

`scripts/package.sh` builds `dist/jsh.zip`, which includes the crates
jsh depends on. It builds and tests without network on any machine that
has Rust. Coding agents should also read [AGENTS.md](AGENTS.md).

## Uninstall

```bash
cargo jsh --uninstall
```

This removes the block from your shell startup file, the config files, and the
font if jsh installed it. It also removes a Starship that an earlier version of
jsh installed; one you installed yourself stays. If you added the `jsh` command,
also run `cargo uninstall jsh`.

## License

MIT — see [LICENSE](LICENSE). Hack Nerd Font has its own license, included in
`assets/fonts/Hack.tar.xz`.
