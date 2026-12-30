#!/usr/bin/env bash
# Builds the viewer for a browser into web/dist: index.html, verdant.js and
# verdant_bg.wasm. Serve that folder with any web server (see README.md).
#
# Needs the Rust target (rustup target add wasm32-unknown-unknown) and a clang that can
# write wasm32 (tools/web/env.sh says where it looks). wasm-bindgen's command-line tool
# has to be the version in Cargo.lock: the one on PATH is used if it matches, otherwise
# the matching one is installed into target/web-tools. wasm-opt runs if it is installed.
set -euo pipefail
cd "$(dirname "$0")/.."
. tools/web/env.sh

target=wasm32-unknown-unknown
out=web/dist

cargo build --locked --profile web --target "$target" --bin verdant

want=$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/[^0-9.]/, ""); print; exit }' Cargo.lock)
bindgen=
for tool in wasm-bindgen target/web-tools/bin/wasm-bindgen; do
  if command -v "$tool" >/dev/null && [ "$("$tool" --version | awk '{ print $2 }')" = "$want" ]; then
    bindgen=$tool
    break
  fi
done
if [ -z "$bindgen" ]; then
  echo "installing wasm-bindgen-cli $want into target/web-tools"
  cargo install wasm-bindgen-cli --version "$want" --locked --root target/web-tools
  bindgen=target/web-tools/bin/wasm-bindgen
fi

rm -rf "$out"
mkdir -p "$out"
"$bindgen" --target web --no-typescript --remove-name-section --remove-producers-section \
  --out-dir "$out" --out-name verdant "target/$target/web/verdant.wasm"

wasm=$out/verdant_bg.wasm
optimiser=
for tool in wasm-opt /opt/homebrew/opt/emscripten/libexec/binaryen/bin/wasm-opt; do
  if command -v "$tool" >/dev/null; then
    optimiser=$tool
    break
  fi
done
if [ -n "$optimiser" ] && [ -z "${VERDANT_NO_WASM_OPT:-}" ]; then
  before=$(wc -c < "$wasm")
  # It reads which wasm features the file uses from the file. Told to allow every
  # feature it knows, it writes an import section browsers do not read yet.
  "$optimiser" -Os -o "$wasm.opt" "$wasm"
  mv "$wasm.opt" "$wasm"
  echo "wasm-opt: $before -> $(wc -c < "$wasm" | tr -d ' ') bytes"
else
  echo "wasm-opt: not run"
fi

sed "s/__WASM_BYTES__/$(wc -c < "$wasm" | tr -d ' ')/" web/index.html > "$out/index.html"

echo
echo "$out:"
for file in "$out"/*; do
  printf '  %-18s %10d bytes  %10d gzipped\n' "$(basename "$file")" \
    "$(wc -c < "$file")" "$(gzip -9 -c "$file" | wc -c)"
done
