# Gizcraft

An original block survival sandbox for Gizlet handhelds (R36S, R36MAX2), macOS and Windows, written from scratch in Rust and raylib. Explore an endless world, mine, craft, farm, build, and make it through the night.

This repository is being built up; see [DESIGN.md](DESIGN.md) once it lands.

## Building

| Command | What it does |
| --- | --- |
| `./scripts/dev.sh run` | Runs the game on this computer (release build) |
| `./scripts/dev.sh test` | Runs the tests without opening a window |
| `./scripts/dev.sh package [TARGET...]` | Builds `.gzl` packages into `dist/`; see `scripts/package.sh` for each target's tools |

Every push to `main` publishes a development release to the Gizlet Store; tag `v<version>` on `main` for a stable one.

## License

MIT. The packages also carry the licenses of rayui and its fonts, gizlet-device-input and lz4_flex.
