# Working on Rustcraft

Rustcraft is an original block survival sandbox in Rust and raylib for Gizlet OS handhelds (RK3326, Mali-G31 through Panfrost, OpenGL ES 3.0, 1 GB of memory), macOS and Windows. Keep everything playable with a gamepad alone at 640×480.

Use `./scripts/dev.sh run`, `build`, `test`, `bench` or `package [TARGET ...]`. Tests never open a window; screenshots and replays run with a hidden window and must not take the focus.

Everything in the game is original: names, textures (drawn by code in `src/art/`), creatures, interface and sounds. Never copy another block game's or its open-source clones' art, models, sounds or names, and do not name other games in the Store text, the README or code comments.

`gizlet.toml` sets the plain version and the platform packages. Every push to `main` publishes `v<version>-dev.<run number>`. Tag `v<version>` on `main` for a stable release, then raise the version. Preserve `io.gizlet.rustcraft` and the player's save directory. Build and publishing conventions come from [gizlet-dev](https://github.com/gizlet/skill).
