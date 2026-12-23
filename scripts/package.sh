#!/usr/bin/env bash
# Package the working tree as dist/jsh.zip, with the crates it depends
# on, so `cargo test` and `cargo jsh` work from the zip without network.
# The other machine needs a Rust toolchain.
set -euo pipefail
cd "$(dirname "$0")/.."
command -v zip >/dev/null 2>&1 || { echo "zip not found" >&2; exit 1; }

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$STAGE/jsh" dist
cp -R Cargo.toml Cargo.lock .cargo src tests assets themes scripts docs \
  README.md AGENTS.md LICENSE .gitignore "$STAGE/jsh/"

cargo vendor --locked --quiet "$STAGE/jsh/vendor" > /dev/null
cat >> "$STAGE/jsh/.cargo/config.toml" <<'CONF'

# Added by scripts/package.sh: use the bundled crates instead of crates.io.
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "vendor"
CONF

OUT="$PWD/dist/jsh.zip"
rm -f "$OUT"
(cd "$STAGE" && zip -qr "$OUT" jsh -x '*.DS_Store')
echo "==> $OUT"
