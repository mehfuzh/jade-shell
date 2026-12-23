# Add a Nord theme

Roadmap item 1 of 2 (see also tasks/catppuccin-fixes.md).

## Goal

Add `nord` as the 13th theme: an arctic, north-bluish palette
(Nord by Sven Greb, MIT). It must work everywhere the other themes do:
picker, `--theme nord`, `--offline`, `--out`, kitty, Starship and the
iTerm2 dynamic profile. No network is available: every value you need is
in this file.

## Palette (official Nord, nord0–nord15)

| name  | hex     | | name  | hex     |
|-------|---------|-|-------|---------|
| nord0 | #2e3440 | | nord8 | #88c0d0 |
| nord1 | #3b4252 | | nord9 | #81a1c1 |
| nord2 | #434c5e | | nord10| #5e81ac |
| nord3 | #4c566a | | nord11| #bf616a |
| nord4 | #d8dee9 | | nord12| #d08770 |
| nord5 | #e5e9f0 | | nord13| #ebcb8b |
| nord6 | #eceff4 | | nord14| #a3be8c |
| nord7 | #8fbcbb | | nord15| #b48ead |

## Terminal mapping (standard Nord port scheme)

- foreground `#d8dee9` (nord4), background `#2e3440` (nord0)
- cursor `#d8dee9`, url `#88c0d0` (nord8)
- selection_background `#434c5e` (nord2), selection_foreground `#d8dee9`
- ANSI 0–15, in index order:

| idx | hex     | src   | idx | hex     | src   |
|-----|---------|-------|-----|---------|-------|
| 0   | #3b4252 | nord1 | 8   | #4c566a | nord3 |
| 1   | #bf616a | nord11| 9   | #bf616a | nord11|
| 2   | #a3be8c | nord14| 10  | #a3be8c | nord14|
| 3   | #ebcb8b | nord13| 11  | #ebcb8b | nord13|
| 4   | #81a1c1 | nord9 | 12  | #81a1c1 | nord9 |
| 5   | #b48ead | nord15| 13  | #b48ead | nord15|
| 6   | #88c0d0 | nord8 | 14  | #8fbcbb | nord7 |
| 7   | #e5e9f0 | nord5 | 15  | #eceff4 | nord6 |

- Starship: dir `#88c0d0`, ok `#a3be8c`, err `#bf616a`,
  branch `#b48ead`, git `#d08770`, duration `#ebcb8b`.

## Steps

1. Create `themes/nord.json`, modeled on `themes/osaka-jade.json`.
   Keys exactly as in the reference file; all of them are required.
   Use `description`: "Arctic, north-bluish palette".
2. In `src/theme.rs`, add `"nord"` to `MANIFESTS`, after `"tokyo-night"`.
3. Update the theme count in `README.md` and `Cargo.toml` from 12 to 13. The
   banner counts themes itself.
4. Add a row to the theme table in `README.md`: `| ❄️ | nord | Arctic, north-bluish palette |`.

## Constraints

- Do not change any other theme's values or any renderer.

## Verify (no network, no container)

```bash
cargo test                                    # covers every theme in MANIFESTS
cargo jade --theme nord --out out
grep -E 'background +#2e3440' out/.config/kitty/current-theme.conf
grep -cE '^color[0-9]+ +#[0-9a-f]{6}$' out/.config/kitty/current-theme.conf   # must print 16
```

## Acceptance

- [ ] `nord` appears in the picker and in `cargo jade --help`
- [ ] All three renderers emit the exact hex values above
- [ ] `cargo test` passes
