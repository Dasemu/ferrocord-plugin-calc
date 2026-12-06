#!/bin/sh
# Builds the plugin and packs dist/<id>-<version>.ferroplug (+ .sha256).
# Needs: rustup target add wasm32-unknown-unknown, zip (or python3).
set -eu
cd "$(dirname "$0")"

id=$(sed -n 's/^id = "\(.*\)"$/\1/p' plugin.toml | head -n1)
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' plugin.toml | head -n1)
crate=calc # [lib] name in Cargo.toml
cargo build --release --target wasm32-unknown-unknown

target_dir="${CARGO_TARGET_DIR:-target}"
wasm="$target_dir/wasm32-unknown-unknown/release/${crate}.wasm"
out="dist/${id}-${version}.ferroplug"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT

mkdir -p dist
rm -f "$out" "$out.sha256"
cp plugin.toml "$stage/plugin.toml"
cp "$wasm" "$stage/plugin.wasm"
cp README.md "$stage/README.md"
python3 - "$stage" "$out" <<'PY'
import sys, zipfile, os
stage, out = sys.argv[1:3]
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
    for name in ("plugin.toml", "plugin.wasm", "README.md"):
        info = zipfile.ZipInfo(name, date_time=(2020, 1, 1, 0, 0, 0))
        info.compress_type = zipfile.ZIP_DEFLATED
        info.external_attr = 0o644 << 16
        z.writestr(info, open(os.path.join(stage, name), "rb").read())
PY
(cd dist && sha256sum "$(basename "$out")" > "$(basename "$out").sha256")
ls -l dist
cat "$out.sha256"
