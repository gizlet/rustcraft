# Working on Rustcraft

Rustcraft is an original block survival sandbox in Rust and raylib for Gizlet OS handhelds (RK3326, Mali-G31 through Panfrost, OpenGL ES 3.0, 1 GB of memory), macOS, Windows and the web. Keep everything playable with a gamepad alone at 640×480. Read every control through gizlet-device-input, with the player's mapping; the game does not use the mouse.

Use `./scripts/dev.sh run`, `build`, `test`, `bench`, `web`, `test-web` or `package [TARGET ...]`. Tests never open a window; screenshots and replays run with a hidden window and must not take the focus.

The handheld runs OpenGL ES 3.0, like the browser, while desktops run OpenGL 3.3. Decide anything that differs between them from raylib's backend at run time (`render::is_gles`), never from `target_os = "emscripten"`. Check drawing changes with a capture at `RUSTCRAFT_SCALE=0.4375` and `RUSTCRAFT_SIZE=640x480` as well as with `./scripts/dev.sh test-web`, which renders on software GLES.

Everything in the game is original: names, textures (drawn by code in `src/art.rs`), creatures, interface and sounds. Never copy another block game's or its open-source clones' art, models, sounds or names, and do not name other games in the Store text, the README or code comments.

`gizlet.toml` sets the plain version and the platform packages. Every push to `main` publishes `v<version>-dev.<run number>`. Tag `v<version>` on `main` for a stable release, then raise the version. Preserve `io.gizlet.rustcraft` and the player's save directory. The repository was `gizlet/gizcraft` until 2026-12-09, with the id `io.gizlet.gizcraft`. The Store knows a gizlet by its repository, so the rename made Rustcraft a new Store entry, and the id was changed with it on purpose. The only release under the old name was the bootstrap window, which had no saves. Build and publishing conventions come from [gizlet-dev](https://github.com/gizlet/skill).
