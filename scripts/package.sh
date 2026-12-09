#!/bin/sh
# scripts/package.sh [TARGET...]: builds Rustcraft for each target, assembles its app folder in
# dist/rustcraft-TARGET and writes its .gzl to dist/. With no target it builds the Gizlet OS
# package, aarch64-unknown-linux-gnu.
#
# Every target needs Python 3.11+: set PYTHON when `python3` is older or missing.
# - aarch64-unknown-linux-gnu (Gizlet OS): zig, the Rust target, and Gizlet runtime 1's
#   libraylib.so. Set GIZLET_RAYLIB_LIB to the folder holding it; gizlet/os builds it with
#   `bazel build --config=r36s //runtime:raylib`.
# - x86_64-pc-windows-msvc: Windows with Visual Studio's C++ tools, CMake and LLVM (libclang).
# - aarch64-apple-darwin, x86_64-apple-darwin: macOS, CMake and the Rust targets.
# - wasm32-unknown-emscripten: Emscripten 7.0.1, CMake, libclang and the Rust target.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
python=${PYTHON:-python3}
target_dir=${CARGO_TARGET_DIR:-target}
[ $# -gt 0 ] || set -- aarch64-unknown-linux-gnu

fail() {
    echo "$1" >&2
    exit 1
}

host=$(uname -s)
for target in "$@"; do
    case "$target" in
        aarch64-unknown-linux-gnu)
            : "${GIZLET_RAYLIB_LIB:?set GIZLET_RAYLIB_LIB to the folder holding runtime 1 libraylib.so}"
            [ -f "$GIZLET_RAYLIB_LIB/libraylib.so" ] || fail "no libraylib.so in $GIZLET_RAYLIB_LIB"
            ;;
        x86_64-pc-windows-msvc)
            case "$host" in
                MINGW* | MSYS* | CYGWIN*) ;;
                *) fail "$target packages build only on Windows; CI builds them on windows-2025" ;;
            esac
            ;;
        aarch64-apple-darwin | x86_64-apple-darwin)
            [ "$host" = Darwin ] || fail "$target packages build only on macOS; CI builds them on macos-15" ;;
        wasm32-unknown-emscripten) : ;;
        *) fail "gizlet.toml declares no package for $target" ;;
    esac
done

version=$("$python" -c 'import tomllib; print(tomllib.load(open("gizlet.toml", "rb"))["version"], end="")')

. scripts/package-files.sh

for target in "$@"; do
    if [ "$target" = wasm32-unknown-emscripten ]; then
        bash scripts/web.sh
        "$python" scripts/pack.py dist/web "$target"
        continue
    fi
    exe=rustcraft
    if [ "$target" = aarch64-unknown-linux-gnu ]; then
        # bindgen reads raylib.h for the device: give it zig's glibc headers.
        zig_lib=$(zig env | sed -n -e 's/.*\.lib_dir = "\(.*\)".*/\1/p' -e 's/.*"lib_dir": *"\([^"]*\)".*/\1/p')
        inc=$zig_lib/libc/include
        [ -d "$inc/generic-glibc" ] || fail "zig's glibc headers are missing under $inc"
        CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$root/scripts/zig-cc" \
            CC_aarch64_unknown_linux_gnu="$root/scripts/zig-cc" \
            BINDGEN_EXTRA_CLANG_ARGS_aarch64_unknown_linux_gnu="-isystem $inc/aarch64-linux-gnu -isystem $inc/generic-glibc -isystem $inc/any-linux-any" \
            GIZLET_APP_VERSION="$version" \
            cargo build --release --locked --target "$target" --features gizlet-os
    else
        case "$target" in *-windows-*) exe=rustcraft.exe ;; esac
        GIZLET_APP_VERSION="$version" cargo build --release --locked --target "$target"
    fi

    out=dist/rustcraft-$target
    rm -rf "$out"
    mkdir -p "$out/bin" "$out/licenses"
    cp "$target_dir/$target/release/$exe" "$out/bin/$exe"
    # Gizlet OS provides Gizlet Sans in the Runtime; the desktop packages carry it.
    if [ "$target" != aarch64-unknown-linux-gnu ]; then
        mkdir -p "$out/fonts"
        cp assets/fonts/GizletSans-Regular.ttf assets/fonts/GizletSans-Bold.ttf assets/fonts/phosphor-icons.json "$out/fonts/"
    fi
    if [ -d assets/audio ]; then
        mkdir -p "$out/assets"
        cp -R assets/audio "$out/assets/"
    fi
    copy_licenses "$out" "$target"
    "$python" scripts/pack.py "$out" "$target"
done
