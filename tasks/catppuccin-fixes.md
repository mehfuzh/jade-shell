# Fix the Catppuccin palettes (all four flavors)

Roadmap item 2 of 2 (see also tasks/nord-theme.md).

## What is wrong today (in themes/catppuccin-*.json)

- `catppuccin-frappe`: the whole palette is actually Mocha's — background
  `#11111b` is Mocha crust, and `#f38ba8`/`#a6e3a1`/`#89b4fa` are Mocha
  red/green/blue. Foreground `#d9dbbe` is not a Catppuccin color at all.
- `catppuccin-macchiato`: background `#1e1e2e` is Mocha base (should be
  `#24273a`); same wrong Mocha ANSI set; same bogus `#d9dbbe` foreground.
- `catppuccin-latte`: every bright color duplicates its normal color;
  color0 `#e6e9ef` is mantle (a background shade — invisible as "black");
  color7/color15 are text/subtext0 (dark) instead of light surfaces;
  magenta is mauve `#8839ef` instead of pink `#ea76cb`.
- `catppuccin-mocha`: brights duplicate normals; color7 `#bac2de` and
  color15 `#a6adc8` are swapped versus upstream.
- All dark flavors: selection_background `#81849c` is not a Catppuccin
  color. Upstream selects with rosewater background and base foreground.

No network is available; the corrected values below are copied from the
official catppuccin/kitty port (MIT). Apply them to the four
`themes/catppuccin-<flavor>.json` manifests.

## Corrected values (upstream catppuccin/kitty)

Common per flavor: cursor = url = selection_background = rosewater;
selection_foreground = background (base). C0..C15 below are ANSI index
order (C8 = ANSI 8). Starship: dir = blue, ok = green, err = red,
branch = pink (color5), git = peach, duration = yellow.

### latte (light)
fg #4c4f69  bg #eff1f5  rosewater #dc8a78  peach #fe640b
C0  #5c5f77  C1  #d20f39  C2  #40a02b  C3  #df8e1d
C4  #1e66f5  C5  #ea76cb  C6  #179299  C7  #acb0be
C8  #6c6f85  C9  #de293e  C10 #49af3d  C11 #eea02d
C12 #456eff  C13 #fe85d8  C14 #2d9fa8  C15 #bcc0cc

### frappe
fg #c6d0f5  bg #303446  rosewater #f2d5cf  peach #ef9f76
C0  #51576d  C1  #e78284  C2  #a6d189  C3  #e5c890
C4  #8caaee  C5  #f4b8e4  C6  #81c8be  C7  #a5adce
C8  #626880  C9  #e67172  C10 #8ec772  C11 #d9ba73
C12 #7b9ef0  C13 #f2a4db  C14 #5abfb5  C15 #b5bfe2

### macchiato
fg #cad3f5  bg #24273a  rosewater #f4dbd6  peach #f5a97f
C0  #494d64  C1  #ed8796  C2  #a6da95  C3  #eed49f
C4  #8aadf4  C5  #f5bde6  C6  #8bd5ca  C7  #a5adcb
C8  #5b6078  C9  #ec7486  C10 #8ccf7f  C11 #e1c682
C12 #78a1f6  C13 #f2a9dd  C14 #63cbc0  C15 #b8c0e0

### mocha
fg #cdd6f4  bg #1e1e2e  rosewater #f5e0dc  peach #fab387
C0  #45475a  C1  #f38ba8  C2  #a6e3a1  C3  #f9e2af
C4  #89b4fa  C5  #f5c2e7  C6  #94e2d5  C7  #a6adc8
C8  #585b70  C9  #f37799  C10 #89d88b  C11 #ebd391
C12 #74a8fc  C13 #f2aede  C14 #6bd7ca  C15 #bac2de

## Constraints

- Change only the four catppuccin manifests. No renderer or other-theme changes.

## Verify (no network, no container)

```bash
cargo test
for f in latte frappe macchiato mocha; do
  cargo jade --theme catppuccin-$f --out out-$f
  cat out-$f/.config/kitty/current-theme.conf   # compare against the tables above
done
```

## Acceptance

- [ ] frappe bg is #303446, macchiato bg is #24273a (no Mocha leakage)
- [ ] no bright color equals its normal color in any flavor
- [ ] mocha C7 #a6adc8, C15 #bac2de (un-swapped)
- [ ] latte magenta is pink #ea76cb; C0/C7/C15 are the surface/subtext values above
- [ ] selections use rosewater bg + base fg in all flavors
- [ ] `cargo test` passes
