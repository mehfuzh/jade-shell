# Working on jade-shell in a sandbox

No network, container or package install is needed. You need bash (3.2 or
newer) and standard tools such as `sed` and `awk`; `python3` is optional and
adds a JSON check to the tests.

## Generate a theme

```bash
HOME="$PWD/out" bash jade.sh --theme dracula --generate
```

Files land in `out/.config/` and `out/Library/`. Always set `HOME` as above:
without it, the script overwrites the real user's terminal config.

## Test

```bash
bash scripts/test.sh
```

Uses a throwaway `HOME`. Run it after every change.

## Don't run these in the sandbox

- `./jade.sh` without `--generate` or `--offline`, and `scripts/container.sh`:
  they build a container image, which needs a runtime and network.
- `./jade.sh --uninstall`: it deletes config files and Starship.

## Layout

- `jade.sh`: everything (picker, palettes, renderers). Must work on bash 3.2:
  no associative arrays, no fractional `read -t`.
- `themes/<name>.json`: optional manifest that overrides the built-in palette.
  Parsed with `sed`, so keep one key per line and `ansi` on a single line.
- To add a theme: add its name to `THEME_LIST` and `theme_desc` in `jade.sh`,
  then add a manifest or a palette in `theme_palette`.
- `scripts/package.sh`: builds `dist/jade-shell.zip`.
