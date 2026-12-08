#!/bin/sh
# store/capture.sh: renders the Store cover and screenshots with the game's own capture mode
# (a hidden window, no focus taken), from a release build. Run from the repository root:
#   cargo build --release && sh store/capture.sh
# The icon comes from store/icon.html: node scripts/store-art.mjs store/icon.html assets/icon.png 512 512
set -eu
bin=${RUSTCRAFT_BIN:-target/release/rustcraft}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

shot() {
    out=$1
    shift
    env GIZLET_LANG=en GIZLET_SAVE_DIR="$work" RUSTCRAFT_VIEW=8 RUSTCRAFT_SEED=20261209 RUSTCRAFT_CAPTURE="$work/shot.png" "$@" "$bin" >/dev/null 2>&1
    mv "$work/shot.png" "$out"
    echo "$out"
}

shot store/cover.png RUSTCRAFT_SCENE=cover RUSTCRAFT_POS=192,76,0 RUSTCRAFT_LOOK=0.15,-0.16 RUSTCRAFT_SIZE=1920x1080
shot store/play.png RUSTCRAFT_SCENE=hud RUSTCRAFT_POS=192.5,59,0.5 RUSTCRAFT_LOOK=0.2,-0.12 RUSTCRAFT_SIZE=1024x768
shot store/crafting.png RUSTCRAFT_SCENE=inventory RUSTCRAFT_POS=200.5,63,6.5 RUSTCRAFT_LOOK=0.9,-0.2 RUSTCRAFT_SIZE=1024x768
shot store/world.png RUSTCRAFT_SCENE=world RUSTCRAFT_POS=192,84,0 RUSTCRAFT_LOOK=4.71,-0.28 RUSTCRAFT_SIZE=1024x768
shot store/journal.png RUSTCRAFT_SCENE=journal RUSTCRAFT_POS=200.5,63,6.5 RUSTCRAFT_LOOK=0.9,-0.2 RUSTCRAFT_SIZE=1024x768
shot store/title.png RUSTCRAFT_SCENE=title RUSTCRAFT_SIZE=1024x768
