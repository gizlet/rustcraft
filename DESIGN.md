# How Rustcraft works

Rustcraft is an original block survival sandbox. It has to run smoothly on an RK3326 handheld (four Cortex-A35 cores, a Mali-G31 through Panfrost, OpenGL ES 3.0, 1 GB of memory) and play with a gamepad alone at 640×480. Nearly every choice below follows from that.

## The game

- **World**: endless in both directions up to ±100,000 blocks, 128 blocks tall, sea level 48. Six biomes: plains, forest, taiga, snowfield, desert and ocean. Below ground there are tunnels and caverns, with lava under y 10. There are five ores (coal, copper, iron, gold, crystal), and water and lava flow; where they meet they turn to stone.
- **Time**: a day lasts 20 minutes, and the world ticks 20 times a second. Crops, saplings, grass, farmland and leaf decay advance on random ticks.
- **Survival**: health, hunger, oxygen and burning. Armor (leather, iron, crystal) absorbs damage, and how much depends on difficulty (peaceful, normal, hard). On death you drop your items, which stay where you fell for five minutes; a bed sets where you respawn.
- **Making things**: five tool tiers (wood, stone, copper, iron, crystal) and 69 recipes, including the bow and arrows, buckets, shears, doors, beds, chests and the furnace. Crafting is a list: the side panel shows what you can make from your inventory, and more appears near a workbench. A furnace smelts and cooks with any fuel.
- **Creatures**. The puffbird, hornox and fluffle wander, flee, follow wheat and breed. Shears take wool from fluffles. Cats and dogs wander without feeding or breeding. Ponies can be ridden and travel with the player across column boundaries. The mossling (comes out of the shade at night and burns in sunlight), shardmite (deep caves) and lanternwisp (hovers at night and throws fireballs) are hostile. Hostiles appear 24 to 44 blocks from the player where the light is 7 or less, at most 12 at a time on normal and 18 on hard.
- **Creative**: flight, every block from a palette, no damage.
- **Journal**: 25 milestones in five chapters, from "chop a tree" to "wear full crystal armor", so a new player always knows what to try next.
- **Two languages**: every string lives in `src/text.rs` as a Chinese and English pair, and all text is drawn in Gizlet Sans. The language follows `GIZLET_LANG` until the player changes it in Settings.

## Scheduling

| Native thread | Work |
| --- | --- |
| Main | Input, simulation, drawing, uploading meshes |
| Workers (`src/jobs.rs`, up to 3) | Generating or loading columns, meshing |
| Writer (`src/save.rs`) | Writing column files and text files |
| Music (`src/audio.rs`) | Composing the next piece |

Columns are 16×16×128 blocks split into eight sections of 16 high, and each section sits behind an `Arc`. A meshing job takes a snapshot of the 3×3 columns around its own, which costs eight pointer copies per column. An edit on the main thread copies just the section it changes (`Arc::make_mut`). Nothing is locked.

In the `wasm32-unknown-emscripten` build the browser calls Rust once per animation frame. Each streaming pass executes at most two queued jobs, using the same priority, generator, lighting and mesher as native. The web view distance starts at three columns. Music composition advances one beat per frame. When the page is hidden or `guest().active()` becomes false, the game clock and music pause. Page lifecycle and host activity events also save a world in play, even after animation frames have stopped. It resets the frame delta when play resumes.

## World generation

`src/gen.rs` builds a column from the seed alone, with value noise over integer hashes and nothing but `f32` arithmetic. The same seed gives the same world on ARM and x86, and a test pins a fingerprint of the terrain. Trees that cross a column border are placed from the same hash on both sides. Generator 1 must never change, or saved worlds would grow differently at their edges: a different generator would be number 2, and `world.txt` records which one a world uses.

## Meshing and light

`src/mesh.rs` works on a 48×48×128 area: the column plus its eight neighbors.

1. **Light**: sky light falls straight down and then spreads by breadth-first search, and torches, lava and glowing blocks spread block light the same way. Both are 0–15, packed into one byte per block.
2. **Greedy faces**: for each direction and slice, neighboring faces with the same tile and the same light merge into one quad. A flat meadow takes a handful of quads.
3. **Smooth light and occlusion**: each corner averages the light of the blocks it touches and darkens where they close it in.
4. **Special shapes**: water, glass, leaves, plants, torches, crops, ladders, doors, fences, beds and slabs each have their own geometry.
5. **Visibility**: a flood fill records which faces of each section see each other, so caves out of sight are skipped.

A vertex is 12 bytes: three `i16` positions, then six bytes for the corner's texture coordinates, tile, sky light, block light and face.

## Drawing

`src/render.rs` draws through raw `rlgl`, with its own shaders:

- Meshes are grouped into **clusters** of 2×2 columns × 4 sections. Each cluster has one vertex buffer per pass (opaque, cut-out, water) and takes one draw call per pass. A changed cluster gets new buffers, because rewriting one the GPU may still read stalls Panfrost.
- Only 2 to 4 clusters are uploaded per frame, nearest first, so walking never hitches.
- Sections are culled by the frustum and by the visibility flood fill.
- Tiles repeat across a greedy quad with `fract()` in the fragment shader.
- Creatures, dropped items, the held item and the block outline are boxes, drawn instanced 24 to a call. Their matrices go up through `rlSetUniformMatrices`, which has desktop GL transpose the array but cannot on GLES. So the order is picked from raylib's backend at run time (`is_gles`): the handheld is GLES like the browser.
- On the handheld the 3D scene is rendered at 0.4375 of the screen size (448×336 on a 1024×768 screen) and scaled up; the interface is drawn at full resolution on top.

The handheld's budget is about 22,000 triangles and 35 draw calls in a frame. The default view distance (3 columns on the handheld, 8 on a desktop) is set to stay inside it. `./scripts/dev.sh bench` checks this on a fixed route.

## Interface

`src/app.rs` holds the screens (title, world list, new world, keyboard, game) and the overlays (pause, settings, journal, inventory, death). `src/invui.rs` lays out the inventory from the screen size in rayui's logical units, with the short side 720 high. On a 640×480 screen that is 960×720, and every panel is sized to fit it. The D-pad moves a focus between slots, recipes and tabs in all four directions.

Every control comes through gizlet-device-input, with the player's mapping, and the mouse is not used. While playing, the left stick walks and strafes and the right stick looks. The D-pad walks forward and back and turns, so a keyboard alone can play: the device-input defaults give it the D-pad (WASD and the arrows) and the right stick's up and down (R and F), but no keys for turning.

On the web, `gizlet-device-input` consumes the Gizlet guest SDK’s mapped state and text input. The handheld shell sizes the framebuffer from `gizletViewport`, including pixel density and changes in the player’s size. In hosted play, the outer player keeps keyboard focus.

## Saving

```
<save dir>/worlds/<world>/
  world.txt         name, seed, generator, mode, difficulty, time, spawn, look
  player.txt        position, health, hunger, inventory, journal
  columns/<rx>.<rz>/<x>.<z>.col   one folder per 32×32 columns
<save dir>/settings.txt
```

The text files are `key value` lines; unknown keys are skipped, so an older version still reads a newer file. Only columns that were changed, or that hold chests, furnaces, creatures or dropped items, get a file: `GZC1`, then the column's blocks, block states, chests, furnaces, creatures and dropped items, compressed with LZ4. The game saves every 60 seconds, on pause, on quit, and when Gizlet OS sends `SIGTERM`. A stack held in the inventory screen is saved with the player and goes back into the inventory on loading.

Each save is one batch: every changed column, the columns holding chests, creatures or items, `world.txt` and `player.txt` together, so an item moved between a chest and the inventory is never in neither. A column that unloads is not saved on its own. It stays in memory until a whole save carrying it is on disk, and coming back to it loads it from there rather than from an older file.

The IO thread encodes the columns and commits each batch in three steps. First the whole batch goes into `journal.bin`: written to a temporary file, synced, renamed into place, and its folder synced. Then each file goes in the same way, and every folder that changed is synced. Then the journal is removed. Opening a world finishes a save whose journal is still there, so a crash or a flat battery at any moment leaves the old save or the new one. If that cannot be done, the world does not open and the world list says why.

A batch that fails (a full card, for example) stays queued, is joined by later saves and is tried again with each. Its error shows on screen until it is written, and Save and quit stays in the game rather than lose it. Saving on the death screen reopens on the death screen.

A column is generated only when it has no file. If its file cannot be read, or a newer version wrote it, the column stays out of the world (unloaded places are solid), the error shows, and it is tried again every few seconds. Its file is never written over. A damaged file is renamed `.col.damaged-<time>`, keeping its bytes, and the column is generated again.

### Browser saves

The shell waits for `guest().ready` before Rust restores the save files into Emscripten’s memory filesystem. In the gizlet.io player, each world has its own random identifier and its own guest storage key. A completed batch submits a checksummed snapshot of that world’s metadata, player and columns together. Creating, copying, renaming or deleting a world updates only its own key. Settings have a separate key. Two tabs can therefore save different worlds independently. If both edit the same world, the last submitted version wins. A standalone page uses one snapshot for its profile and checks for another tab’s changes before writing.

The hosted player limits a game's saves to 2,000,000 UTF-16 code units, including keys and encoded values. The game checks the budget using the saves the SDK has supplied. A detectable failure restores the previous file tree and retains the batch for retry. An unreadable snapshot stops startup to preserve the stored data. Hosted writes return when the snapshot is sent to the parent frame. Immediate tab closure, a full browser profile or concurrent writes that exhaust the shared quota can prevent a submission from reaching persistent storage. Standalone writes are read back through the SDK, which can fall back to memory if the browser blocks storage access.

## Tests

`./scripts/dev.sh test` runs everything without a window. It covers the noise fingerprint, meshing, lighting, collision (including slow frames, arrows and doors), inventory and crafting rules, the save format, the journal, retried saves and columns kept until they are written, and replays of real play: walking, turning with the D-pad, digging and picking up, crafting the first pickaxe, smelting, water flow, a night attack, dying and respawning, and saving then loading a world with chests, dropped items and a held stack.

`./scripts/dev.sh test-web` creates a world through the menus, turns the player, saves, reloads the page and checks the restored facing in the WebAssembly build. It runs both on a standalone page and with a host using `connectFrame` and the player sandbox and CSP.

`RUSTCRAFT_CAPTURE` renders one picture from a hidden window; `store/capture.sh` uses it to make the Store art.
