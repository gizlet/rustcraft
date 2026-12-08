# Assets

Rustcraft draws its textures, icons, creatures and sky in code (`src/art.rs`, `src/mobs.rs`, `store/icon.html`) and synthesizes its sounds and music (`src/audio.rs`). The one third-party asset is the font.

## Gizlet Sans (`fonts/`)

These files are the `share/fonts` folder of Gizlet OS Runtime 1, unchanged, from the image published with Gizlet OS v0.5.7:

| File | SHA-256 |
| --- | --- |
| `gizlet-runtime-1.sqfs` (`https://gizlet.io/assets/releases/v0.5.7/runtime/gizlet-runtime-1.sqfs`) | `167b8f23b5bfac583587050d64e4c854d79beebf063b196fbcd4c7b371e4c24d` |
| `GizletSans-Regular.ttf` | `61c3c9943eda75d2fb8659a86d935a577cac39df9dc6fc540ad8a2a551b76771` |
| `GizletSans-Bold.ttf` | `2f182eb33467b60ebb9d7d3ee29a05648542556113162be036853f16fdbd9313` |

On Gizlet OS the game uses the Runtime's own copy, which the system names in `GIZLET_FONT_DIR`, so the handheld package does not carry these. The macOS and Windows packages carry them in `fonts/`, and the game points `GIZLET_FONT_DIR` there when nothing else has set it. Gizlet Sans is under the SIL Open Font License 1.1 (Atkinson Hyperlegible Next, Noto Sans CJK SC) and MIT (Phosphor Icons); the notices are beside the fonts.
