#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"

if ! command -v wasm-pack >/dev/null 2>&1; then
  echo "wasm-pack not found. Install it from https://rustwasm.github.io/wasm-pack/installer/" >&2
  exit 1
fi

wasm-pack build --target web --release --out-dir web/pkg --out-name mecha_clash

echo
echo "Build complete: web/pkg"
echo "Serve the game with:"
echo "  cd web && python3 -m http.server 8080"
echo "Then open http://localhost:8080"
