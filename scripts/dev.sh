#!/usr/bin/env bash
# scripts/dev.sh run|build|test|bench|web|test-web|package [arguments]
set -euo pipefail

cd "$(dirname "$0")/.."
mode=${1:-}
if [[ $# -gt 0 ]]; then
    shift
fi

case "$mode" in
    run) exec cargo run --locked --release "$@" ;;
    build) exec cargo build --locked "$@" ;;
    test) exec cargo test --locked "$@" ;;
    # The benchmark flight: a fixed seed and route, frame times printed at the end.
    bench) RUSTCRAFT_BENCH=1 exec cargo run --locked --release "$@" ;;
    package) exec bash scripts/package.sh "$@" ;;
    web) exec bash scripts/web.sh ;;
    test-web)
        node --test web/saves.test.mjs
        source scripts/package-files.sh
        if [[ -z ${GIZLET_INPUT_SDK:-} ]]; then
            input_dir=$(crate_dir wasm32-unknown-emscripten gizlet-device-input)
            export GIZLET_INPUT_SDK="$input_dir/web/src"
        fi
        exec node web/playtest.mjs "$@" ;;
    *)
        printf '%s\n' 'Usage: scripts/dev.sh {run|build|test|bench|web|test-web|package} [arguments]' >&2
        exit 2
        ;;
esac
