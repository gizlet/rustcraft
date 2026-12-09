# Shared by native and browser packaging. Resolve dependencies from Cargo.lock.
crate_dir() {
    cargo metadata --locked --format-version 1 --filter-platform "$1" |
        "${PYTHON:-python3}" -c 'import json, pathlib, sys; print(next(pathlib.Path(p["manifest_path"]).parent.as_posix() for p in json.load(sys.stdin)["packages"] if p["name"] == sys.argv[1]))' "$2"
}

copy_licenses() {
    mkdir -p "$1/licenses"
    cp LICENSE "$1/licenses/rustcraft-MIT.txt"
    cp assets/ASSETS.md "$1/licenses/assets.md"
    if [ "$2" != aarch64-unknown-linux-gnu ]; then
        cp assets/fonts/NOTICE.txt "$1/licenses/GizletSans-NOTICE.txt"
        cp assets/fonts/Atkinson-OFL.txt assets/fonts/Noto-OFL.txt assets/fonts/Phosphor-MIT.txt "$1/licenses/"
    fi
    rayui_dir=$(crate_dir "$2" rayui)
    cp "$rayui_dir/LICENSE" "$1/licenses/rayui-MIT.txt"
    cp "$rayui_dir"/fonts/*.txt "$1/licenses/"
    cp "$(crate_dir "$2" gizlet-device-input)/LICENSE" "$1/licenses/gizlet-device-input-MIT.txt"
    cp "$(crate_dir "$2" lz4_flex)/LICENSE" "$1/licenses/lz4_flex-MIT.txt"
}
