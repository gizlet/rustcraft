# Rustcraft

An original block survival sandbox for Gizlet handhelds (R36S, R36MAX2), macOS and Windows, written from scratch in Rust and raylib. Explore an endless world, mine, craft, farm, build, and make it through the night. In Chinese and English.

Install it from the Gizlet Store. [DESIGN.md](DESIGN.md) describes the game and how it is built.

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
| Select | Journal | | O |

Every key and button goes through [gizlet-device-input](https://github.com/gizlet/device-input), so the player's mapping in the Launchers applies; the keyboard column is its defaults. The game does not use the mouse.

## Building

| Command | What it does |
| --- | --- |
| `./scripts/dev.sh run` | Runs the game on this computer (release build) |
| `./scripts/dev.sh test` | Runs the tests without opening a window, including replays of real play |
| `./scripts/dev.sh bench` | Flies the benchmark route for three minutes and prints frame times, draw calls and triangles |
| `./scripts/dev.sh package [TARGET...]` | Builds `.gzl` packages into `dist/`; `scripts/package.sh` lists each target's tools |
| `sh store/capture.sh` | Renders the Store cover and screenshots from a release build |

Every push to `main` publishes a development release to the Gizlet Store; tag `v<version>` on `main` for a stable one.

There is no browser version yet: the world streams columns through worker threads and saves to files, which the web build would need replaced. It is planned after 1.0.

### Environment

| Variable | Effect |
| --- | --- |
| `GIZLET_SAVE_DIR` | Where worlds and settings are kept (on a desktop without it: the user's application data folder) |
| `GIZLET_LANG` | `zh` or `en` |
| `GIZLET_FONT_DIR` | Gizlet Sans; Gizlet OS sets it, the desktop packages carry `fonts/` |
| `RUSTCRAFT_VIEW=N` | The default view distance in columns |
| `RUSTCRAFT_SCALE=K` | The 3D resolution relative to the screen (0.4375 on the handheld) |
| `RUSTCRAFT_PERF=1` | Start with the performance panel |
| `RUSTCRAFT_CAPTURE=FILE.png` | Render one picture and exit, with `RUSTCRAFT_SCENE`, `RUSTCRAFT_POS`, `RUSTCRAFT_LOOK` and `RUSTCRAFT_SIZE`; the window stays hidden |

On the handheld these can go in `dev.env` in the save folder, one `NAME=VALUE` a line.

## License

MIT. The packages also carry the licenses of rayui and its fonts, gizlet-device-input, lz4_flex and Gizlet Sans ([assets/ASSETS.md](assets/ASSETS.md)).
