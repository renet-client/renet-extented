# Repository Map

ReNet is organized as a Rust Cargo workspace under `crates/`, paired with repository-local YAML translations in `data/`, build automation in `scripts/`, documentation in `docs/`, and an auto-fetched upstream DDNet resource checkout in `build/ddnet-resources/`.

---

## 1. Top-Level Directory Layout

| Path | Purpose |
| --- | --- |
| `Cargo.toml`, `Cargo.lock` | Workspace definition (`version = "20.4.0"`, Rust edition `2024`, profiles) and locked dependencies |
| `LICENSE`, `README.md` | Project licenses (`MIT` for ReNet; preserved `zlib`, `CC-BY-SA 3.0`, and `SIL OFL 1.1` upstream notices) and overview |
| `crates/` | All workspace crates (production client, engine, server wrapper, and parity test crates) |
| `android/` | Android Gradle application (`de.shareui.renet_e`), `AndroidManifest.xml`, Kotlin `ClientActivity.kt` & `ServerService.kt`, editable SDL2 Java sources (`org.libsdl.app`), and app icons/strings |
| `data/` | Repository-owned runtime data: YAML localization files in `data/languages/`, custom fonts in `data/fonts/`, audio in `data/audio/`, custom assets in `data/assets/`, and bundled skins in `data/skins/` |
| `scripts/` | Build scripts (`dev.py` for host/Android dev builds, `androidBuild.py` for `cargo-ndk` + Gradle staging, `release.py` for portable `.tzst`/`.zip`/`.apk` artifacts) |
| `docs/` | Developer documentation (`build.md`, `resources.md`, `map.md`, `features.md`) |
| `build/` | Build-time artifacts (gitignored): `ddnet-resources/`, `res.json` manifest, `android/stage/` APK staging, and release outputs in `build/output/` |
| `target/` | Cargo build outputs, `target/vendor-gen/` generated reference C++ files, and staged `data/` next to binaries |

---

## 2. Crate Architecture & Roles

### 2.1 Core, Protocol & World Data
| Crate | Package Name | Role |
| --- | --- | --- |
| `crates/shared` | `renet-shared` | Port of DDNet `src/base/str.cpp` (C-string, UTF-8, truncation/sanitizing helpers) and `src/engine/shared` primitives (packer, Huffman compression, checksums) |
| `crates/protocol` | `renet-protocol` | Generated 0.6/DDNet & 0.7 network protocol messages, snapshot objects, UUID messages, and `g_pData` content tables |
| `crates/snapshot` | `renet-snapshot` | Snapshot items, delta compression, snapshot storage, and snapshot builder (`engine/shared/snapshot`) |
| `crates/map` | `renet-map` | Datafile container reader/writer, map items/layers loader, and map collision (`game/collision`, `engine/shared/datafile`) |
| `crates/demo` | `renet-demo` | Demo recording, playback, slicing, and ghost file handling (`engine/shared/demo`, `engine/client/ghost`) |
| `crates/net` | `renet-net` | Client UDP networking, packet chunks, connection state machine, STUN, and DNS host lookup (`base/net`, `engine/shared/network*`) |
| `crates/console` | `renet-console` | Command console, config variables, binds, and line reader (`engine/shared/console`, `config`, `linereader`); optional `parity` feature |

### 2.2 Graphics, Audio, Video & Windowing
| Crate | Package Name | Role |
| --- | --- | --- |
| `crates/image` | `renet-image` | Image structures, color/pixel manipulation, and PNG load/save (`CImageInfo`, `image_manipulation`, `image_loader`) |
| `crates/graphics` | `renet-graphics` | Graphics command-buffer frontend (`CGraphics_Threaded`), `Backend` trait, GPU capabilities/list types (including `fx_shaders`), primitive batching, shared custom FX shader sources (`shaders/fx/`), and custom FX quad submission for OpenGL and Vulkan (`FxShaderId`, `Command::RenderFxQuad`, `Graphics::supports_fx_shaders`, `draw_fx_quad*`) |
| `crates/backend-gl` | `renet-backend-gl` | Pure-Rust OpenGL 3.3 backend (`CCommandProcessorFragment_OpenGL3_3` + GLSL compiler/preprocessor) using `glow`, with custom FX program compilation, uniforms, and lifecycle isolated in `src/fx.rs` (`fx_shaders = true`, executes `Command::RenderFxQuad`) |
| `crates/backend-vulkan` | `renet-backend-vulkan` | Vulkan graphics backend compiling DDNet's Vulkan fragment C++ (`cpp/`), isolated custom FX helpers (`cpp/vulkan_fx.{h,inl}`), and GLSL->SPIR-V shaders (`shaders/` and shared `../graphics/shaders/fx/*.frag` with fragment push constants) |
| `crates/sdl` | `renet-sdl` | SDL2 windowing, OpenGL context creation, Vulkan surface/extension glue, Android JNI/asset unpack helpers (`android.rs`), and input handling (`backend_sdl`, `input`) |
| `crates/text` | `renet-text` | FreeType font loading (`fonts/index.json`), glyph atlas packing, and text layout/containers (`CTextRender`) |
| `crates/render` | `renet-render` | Map renderer (`render_map`, `render_layer`, envelopes) and shared tee/particle/entity render tools (`game/client/render`) |
| `crates/sound` | `renet-sound` | Audio mixer, positional voices, Opus/WavPack decoding, and SDL audio output (`engine/client/sound`); optional `cpp-parity` & `videorecorder` features |
| `crates/video` | `renet-video` | Demo-to-MP4 video/audio recorder via FFmpeg (`engine/client/video`, `src/ffmpeg.c`) |

### 2.3 Client Engine, Game Logic & UI
| Crate | Package Name | Role |
| --- | --- | --- |
| `crates/engine` | `renet-engine` | Client engine services: `Storage` (paths, config/asset I/O), `Jobs`, `Http` (curl), JSON (`serde_json` wrapper), server info, server browser, friends, favorites |
| `crates/client` | `renet-client` | Core engine client loop (`engine/client/client.cpp`): server connection, map download, snapshots, demo/rcon integration; also builds `renet-engine-stub` |
| `crates/game` | `renet-game` | Shared game physics (`gamecore`), tuning parameters, DDRace teams, and client-side prediction world |
| `crates/ui` | `renet-ui` | Immediate-mode UI framework (`CUi`, `CUIRect`, `CScrollRegion`, `CListBox`, `CLineInput`, tooltips, built-in popups); optional `parity` feature |
| `crates/editor` | `renet-editor` | In-game map editor (`game/editor`): layers, tiles, quads, envelopes, brushes, automap, file browser, embedded local server runner, and extended editor modules (`src/ext/`: linter, link/physics/minimap overlays, brush geometry/mirror/find-replace, quad/envelope helpers, command palette, backups) |
| `crates/extented` | `renet-extented` | Modular extended client features (`src/features/`, including `enhanced_chat.rs`, `enhanced_console.rs`, `resh/`, `config_editor.rs`, `editor_ext/`, `input_prediction.rs`, `input_enhancements.rs`, `auto_margin.rs`, `world_prediction.rs`, `gores.rs`, `gores_prediction.rs`, `keystrokes.rs`, `key_sounds.rs`, `death_spawn_fx.rs`, `hook_fx/`, `weapon_anim.rs`, `freeze_frost.rs`, `freeze_world_fx.rs`, `tee_hitboxes.rs`, `screen_center.rs`, and `bind_feed.rs`), `re_*` command registry (`src/commands.rs`), tooltip-enforced `Extented` settings UI & `Config UI Editor` overlay (`src/ui/`, shared section layout and help headings in `widgets.rs`, `config_editor/`, `enhanced_console.rs`, `qol_hud.rs`, `qol_editor.rs`, `other.rs`, `keystrokes_keysounds.rs`, `network_input.rs` / `network_input_latency.rs`, `jump_height.rs`, `gores.rs`, `visuals_anim.rs`, and `visuals_freeze.rs`), and persistent `settings_extented.cfg` config (`src/config.rs`, separate from `settings_ddnet.cfg`) |
| `crates/gameclient` | `renet-gameclient` | Top-level game client (`game/client/gameclient.cpp`), HUD, menus, scoreboard, chat, camera, YAML localization loader, desktop **`renet`** binary, and Android `librenet.so` (`SDL_main`) `cdylib` |

### 2.4 Server & Build Infrastructure
| Crate | Package Name | Role |
| --- | --- | --- |
| `crates/ddnet-resources` | `renet-ddnet-resources` | Build-time resource manager: clones pinned DDNet commit into `build/ddnet-resources/`, writes `build/res.json`, and generates reference C++ outputs in `target/vendor-gen/` |
| `crates/server` | `renet-server` | Wraps upstream DDNet's CMake build (`game-server` target) to compile and stage **`DDNet-Server`** (`DDNet-Server.exe` on Windows, `libDDNet-Server.so` on Android) alongside its runtime `data/` |

### 2.5 Differential Parity Test Crates (`publish = false`)
These crates compile original DDNet C++ components from `build/ddnet-resources/src/` via `cc` and assert identical behavior against the Rust ports:

| Crate | Package Name | Target Under Test |
| --- | --- | --- |
| `crates/parity` | `renet-parity` | Snapshot, map, game physics, demo, net, engine, client, and gameclient parity |
| `crates/backend-gl-parity` | `renet-backend-gl-parity` | `renet-backend-gl` vs original OpenGL 3.3 C++ backend (offscreen GLX/Xvfb + GL call trace & pixel diff) |
| `crates/graphics-parity` | `renet-graphics-parity` | `renet-graphics` vs `CGraphics_Threaded` |
| `crates/image-parity` | `renet-image-parity` | `renet-image` vs `image.cpp` / `image_manipulation.cpp` / `image_loader.cpp` |
| `crates/render-parity` | `renet-render-parity` | `renet-render` vs `game/map/*.cpp` + `game/client/render*.cpp` |
| `crates/text-parity` | `renet-text-parity` | `renet-text` vs `CTextRender` |

The graphics, render, text, and UI recording backends validate the ReNet window title before adapting that field to the reference trace. They reject unexpected custom FX commands; dedicated graphics and backend tests cover FX submission and OpenGL rendering.

---

## 3. High-Level Dependency Flow

```text
renet-ddnet-resources (build/ddnet-resources + build/res.json)
  |
  +---> renet-server ----------------------> DDNet-Server / DDNet-Server.exe
  |
  +---> renet-backend-vulkan, renet-sdl, renet-sound, renet-video
          |
          v
renet-shared -> renet-protocol -> renet-snapshot / renet-map / renet-net
                                                        |
        +-----------------------------------------------+-----------------------+
        v                                               v                       v
  renet-image -> renet-graphics -> {renet-backend-gl, renet-backend-vulkan}   renet-console
                       |                        |                               |
                       v                        v                               v
                  renet-text -> renet-render -> renet-sdl               renet-engine -> renet-client
                                       |                                        |
                                       +----> renet-ui ----+---> renet-editor --+--> renet-gameclient (`renet`)
                                       |                   |     ^              |
                                       |              renet-game |              |
                                       |                         |              |
                                       +----> renet-engine / renet-game / renet-protocol ---> renet-extented --+
```

---

## 4. Custom FX Shader Layer (OpenGL & Vulkan)

Custom visual effects use shared fragment shader sources and the same graphics commands on both renderers:

- **Capabilities & Command (`crates/graphics/`):** `BackendCaps.fx_shaders` is enabled by both production backends and exposed through `Graphics::supports_fx_shaders()`. Custom shader quads submit `Command::RenderFxQuad { state, shader_id: FxShaderId, params: [f32; 16], vertices: [Vertex; 4] }` through `Graphics::draw_fx_quad` / `Graphics::draw_fx_quad_tl` / `Graphics::draw_fx_freeform`; unsupported backends skip submission.
- **Shared Shader Sources (`crates/graphics/`):** All 17 custom FX fragment shaders live under `shaders/fx/*.frag`: `fx_base_glow.frag`, `fx_hook_magic_tip.frag`, `fx_hook_magic_rope.frag`, `fx_hook_wind.frag`, `fx_hook_rainbow.frag`, `fx_hook_lightning.frag`, `fx_hook_tether.frag`, `fx_hook_burst.frag`, `fx_hook_glow.frag`, `fx_spawn_fx.frag`, `fx_hammer_hit.frag`, `fx_tee_tail.frag`, `fx_weapon_laser.frag`, `fx_cursor_trail.frag`, `fx_cursor_click.frag`, `fx_frost_overlay.frag`, and `fx_ice_block.frag`. `RENET_OPENGL` selects OpenGL input/uniform declarations while keeping the fragment equations shared.
- **OpenGL Program Table (`crates/backend-gl/`):** `src/fx.rs` embeds the shared sources, compiles the FX program table with the existing GLSL compiler, uploads the four parameter vectors through uniforms, and owns program cleanup. Command execution reuses the processor's render state, streaming buffers, and quad indices.
- **Vulkan Pipeline Table (`crates/backend-vulkan/`):** `build.rs` compiles the shared fragment sources as GLSL 450 into SPIR-V and embeds them in `shaders_embed.rs`, using `prim.vert` vertex attributes and fragment push constants (`layout(offset = 32) vec4 gParams[4]`). C++ pipeline table and command dispatch logic remains isolated in `cpp/vulkan_fx.h` and `cpp/vulkan_fx.inl` with minimal hooks in `cpp/shim.cpp` and `cpp/engine/client/backend/vulkan/backend_vulkan.cpp`.
- **Settings UI (`crates/extented/src/ui/`):** FX sections use the normal `begin_section_box(...)` layout on both renderers. **Simple effects** exposes the existing non-shader choices through the unchanged legacy configuration flags and command names.
