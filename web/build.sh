#!/usr/bin/env bash
# Builds the browser version as one self-contained file: dist/index.html
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked -p duel-game --target wasm32-unknown-unknown
miniquad=$(cargo metadata --format-version 1 --locked | python3 -c '
import json, sys, pathlib
p = next(p for p in json.load(sys.stdin)["packages"] if p["name"] == "miniquad")
print(pathlib.Path(p["manifest_path"]).parent)')
mkdir -p dist
python3 - "$miniquad/js/gl.js" target/wasm32-unknown-unknown/release/duel-game.wasm <<'PY'
import base64, gzip, pathlib, sys
loader = pathlib.Path(sys.argv[1]).read_text().replace("</script", "<\\/script")
wasm = base64.b64encode(gzip.compress(pathlib.Path(sys.argv[2]).read_bytes(), 9, mtime=0)).decode()
page = pathlib.Path("web/page.html").read_text()
page = page.replace("/*LOADER*/", loader).replace("/*WASM*/", wasm)
pathlib.Path("dist/index.html").write_text(page)
print(f"dist/index.html: {len(page) // 1024} KB")
PY
