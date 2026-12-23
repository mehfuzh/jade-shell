# Working on jsh in a sandbox

You need a Rust toolchain (1.88 or newer). No container is needed. The zip from
`scripts/package.sh` includes all crates, so it also needs no network; a plain
git checkout downloads them on the first build.

## Generate a theme

```bash
cargo jsh --theme dracula --out out
```

Files land in `out/.config/` and `out/Library/`. Always pass `--out`: without
it, the command installs a font and edits the real user's shell startup file.

## Test

```bash
cargo test
```

Uses throwaway home folders. `tests/prompt.rs` runs the prompts in every zsh and
bash it finds. Run it after every change.

## Don't run these in the sandbox

- `cargo jsh` without `--out`, and `cargo setup`: they install a font and edit shell startup files.
- `cargo jsh --uninstall` without `--out`: it deletes config files.

## Layout

- `src/main.rs`: options, kitty and iTerm2 files, kitty sync, uninstall.
- `src/shell.rs`: colors, prompt and startup file for zsh and bash.
- `src/shell/prompt.*`: the prompts. `prompt.bash` must work in bash 3.2, where
  `$name⇡` breaks: write `${name}⇡`.
- `src/theme.rs`: loads the manifests; `MANIFESTS` sets the picker order.
- `src/render.rs`: theme to file contents (kitty, Starship, iTerm2).
- `src/picker.rs`: banner and interactive picker.
- `src/setup.rs`: installs the font; uninstall removes what jsh installed.
- `themes/<name>.json`: the only source of a theme's colors. All keys are required.
- `Cargo.toml`, `[package.metadata.jsh]`: the font to install.
- `.cargo/config.toml`: the `cargo jsh` and `cargo setup` shortcuts.
- `assets/fonts/Hack.tar.xz`: the bundled font.
- To add a theme: create `themes/<name>.json` and add its name to `MANIFESTS`.
