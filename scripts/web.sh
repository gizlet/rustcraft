#!/usr/bin/env bash
# Build the same game and font assets for the Gizlet Store's browser player.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${EMSDK:?Activate Emscripten 7.0.1 with emsdk_env.sh first}"
source scripts/package-files.sh
target=wasm32-unknown-emscripten
export BINDGEN_EXTRA_CLANG_ARGS_wasm32_unknown_emscripten="--sysroot=$EMSDK/upstream/emscripten/cache/sysroot"
export EMCC_CFLAGS="-sUSE_GLFW=3"
input_dir=$(crate_dir "$target" gizlet-device-input)
GIZLET_APP_VERSION=$("${PYTHON:-python3}" -c 'import tomllib; print(tomllib.load(open("gizlet.toml", "rb"))["version"])')
export GIZLET_APP_VERSION
cargo rustc --locked --release --target "$target" --bin rustcraft -- \
    -C link-arg=--js-library -C "link-arg=$input_dir/web/src/emscripten.js" \
    -C link-arg=--js-library -C "link-arg=$PWD/web/saves.js" \
    -C link-arg=--js-library -C "link-arg=$PWD/web/runtime.js" \
    -C link-arg=-sUSE_GLFW=3 -C link-arg=-sMIN_WEBGL_VERSION=2 -C link-arg=-sMAX_WEBGL_VERSION=2 \
    -C link-arg=-sSTACK_SIZE=4194304 -C link-arg=-sINITIAL_MEMORY=134217728 -C link-arg=-sALLOW_MEMORY_GROWTH=1 \
    -C 'link-arg=-sEXPORTED_FUNCTIONS=_main,_rustcraft_screen,_rustcraft_time,_rustcraft_yaw' \
    -C link-arg=--embed-file -C link-arg=assets/fonts@/fonts

out=dist/web
rm -rf "$out"
mkdir -p "$out"
bin=${CARGO_TARGET_DIR:-target}/$target/release
cp "$bin/rustcraft.js" "$bin/rustcraft.wasm" web/index.html web/handheld.js web/handheld.css "$out/"
copy_licenses "$out" "$target"
# The Gizlet shell has the same MIT notice as this project. Include raylib's
# upstream notice too, as its C code is statically linked into the WebAssembly.
cp "$(crate_dir "$target" raylib-sys)/raylib/LICENSE" "$out/licenses/raylib-zlib.txt"
