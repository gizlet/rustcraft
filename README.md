# Rustcraft

An original block survival sandbox for Gizlet handhelds (R36S, R36MAX2), macOS, Windows and the web, written from scratch in Rust and raylib. Explore an endless world, mine, craft, farm, build, and make it through the night. In Chinese and English.

Install it from the Gizlet Store or choose [Play online](https://gizlet.io/play/github.com/gizlet/rustcraft) on a release with the web package. [DESIGN.md](DESIGN.md) describes the game and how it is built.

## Controls

| Button | Playing | In menus | Keyboard |
| --- | --- | --- | --- |
| Left stick | Move and strafe; a full push for a second sprints | Move the focus | |
| D-pad | Up and down walk (tap up twice to sprint), left and right turn | Move the focus | W A S D, arrows |
| Right stick | Look around | | R, F look up and down |
| R2 | Mine or attack (hold) | | C |
| L2 | Place, use, eat, draw the bow (hold) | | Z |
| A | Jump, swim up; double-tap to fly in Creative | Confirm, pick up or put down | Space, Enter, K |
| B | Sneak (hold); fly down | Back | Backspace, J |
| X | Inventory and crafting | Move an item across | I |
| Y | Drop the held item (hold: the stack) | Take half, put one | U |
| L1, R1 | Hotbar slot | Recipe tab | Q, E |
| L3 | Sprint on or off | | |
| R3 | First or third person | | |
| Start | Pause | | P |
| Select | Tap for the journal, hold to inspect the target | | O |

Every key and button goes through [gizlet-device-input](https://github.com/gizlet/device-input), so the player's mapping in the Launchers applies; the keyboard column is its defaults. The game does not use the mouse.

Aim at a nearby block or creature to see its name. Hold **Select** (default keyboard **O**) to see what it does and which tool to use. Move your aim to inspect another target, then release to dismiss. This works even with **Settings → Show target names** turned off.

Cats and dogs roam the grasslands and woods. To ride a pony, get close, aim at it and press **L2** (Z). Steer as usual, jump with **A** (Space) and dismount on level ground with **B** (J). Saving while riding keeps you on the same pony when you return.

## Building

| Command | What it does |
| --- | --- |
| `./scripts/dev.sh run` | Runs the game on this computer (release build) |
| `./scripts/dev.sh test` | Runs the tests without opening a window, including replays of real play |
| `./scripts/dev.sh bench` | Flies the benchmark route for three minutes and prints frame times, draw calls and triangles |
| `./scripts/dev.sh package [TARGET...]` | Builds `.gzl` packages into `dist/`; `scripts/package.sh` lists each target's tools |
| `./scripts/dev.sh web` | Builds the WebAssembly game to `dist/web/index.html` |
| `./scripts/dev.sh test-web` | Plays the built game in headless Chromium, standalone and inside the sandboxed Gizlet player |
| `sh store/capture.sh` | Renders the Store cover and screenshots from a release build |

Every push to `main` publishes a development release to the Gizlet Store; tag `v<version>` on `main` for a stable one.

### Browser play

For a web build, activate Emscripten 7.0.1, install the `wasm32-unknown-emscripten` Rust target, and use Python 3.11 or newer (`PYTHON=python3.12` selects it). Run `./scripts/dev.sh package wasm32-unknown-emscripten` to build the page and pack its `.gzl` in `dist/`.

For the playtests, first run `npm ci --prefix web` and `web/node_modules/.bin/playwright install chromium`, then `./scripts/dev.sh test-web`. For manual standalone play, serve `dist/web/` over HTTP(S) with the Gizlet input SDK at `/sdk/input/1.js`. The standalone handheld case and the gizlet.io player both accept keyboard and controller input.

Choose **Pause → Save and quit** before closing the page. The player keeps browser saves in the current browser profile, separately from native worlds. Different worlds can be open in different player tabs. Use one tab at a time for each world, since the last save wins if two tabs edit it. All browser worlds share the player's save quota. If a save fills it, the game shows an error and keeps the pending batch. Clearing the site's storage removes its worlds.

### Environment

| Variable | Effect |
| --- | --- |
| `GIZLET_SAVE_DIR` | Where worlds and settings are kept (on a desktop without it: the user's application data folder) |
| `GIZLET_LANG` | `zh` or `en` |
| `GIZLET_FONT_DIR` | Gizlet Sans; Gizlet OS sets it, the desktop packages carry `fonts/` |
| `RUSTCRAFT_VIEW=N` | The default view distance in columns |
| `RUSTCRAFT_SCALE=K` | The 3D resolution relative to the screen (0.4375 on the handheld) |
| `RUSTCRAFT_PERF=1` | Start with the performance panel |
| `RUSTCRAFT_CAPTURE=FILE.png` | Render one picture and exit, with `RUSTCRAFT_SCENE`, `RUSTCRAFT_POS`, `RUSTCRAFT_LOOK`, `RUSTCRAFT_SIZE` and `RUSTCRAFT_SCALE` (0.4375 draws 3D as the handheld does); the window stays hidden |

On the handheld these can go in `dev.env` in the save folder, one `NAME=VALUE` a line.

## License

MIT. The packages also carry the licenses of rayui and its fonts, gizlet-device-input, lz4_flex and Gizlet Sans ([assets/ASSETS.md](assets/ASSETS.md)).
