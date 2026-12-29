---
name: easyhmi-game
description: Design, build, validate and deploy small games or interactive HMI demos for EasyHMI embedded targets (RK3506 + Linux 6.1 + LVGL 9.6 + Rust + DRM/evdev). Use when asked to create/remix an EasyHMI game, scene, UI DSL example, or to validate/deploy a game to the RK3506 5-inch touchscreen.
---

# EasyHMI Game Skill

Adapted from the workflow discipline of OpenGame (`nexu-io/opengame`, Apache-2.0) for EasyHMI's embedded native stack. OpenGame targets browser HTML5/Three.js/Cocos games; EasyHMI targets **Rust + LVGL 9.6 + DRM/KMS + evdev** on RK3506. Do not copy browser runtime assumptions into device code.

## 1. Required Inputs

Before designing or generating, read:

1. `targets/rk3506/device-capability.json` — real display, touch, CPU and memory constraints.
2. `agents/skills/easyhmi-game/references/` — only the references required by the task:
   - `game-brief.md` for brief/acceptance template
   - `game-3c.md` for touch controls and input latency
   - `game-feel.md` for juice, particles and pacing
   - `game-stylization.md` for cohesive visual style
   - `verification-gates.md` for test/release gates
   - `rk3506-target.md` for build/deploy/hardware details
3. Existing examples:
   - `scenes/angry_birds.json` — structured game-scene DSL example
   - `crates/angry-core` + `crates/angry-game` — implementation example
   - `crates/snake-core` + `crates/snake-game` — reference for touch swipe/D-pad flow

## 2. Build Workflow (Fast Track Default)

1. **Pick target and constraints first.** Use `targets/rk3506/device-capability.json`; default viewport 800x480 landscape and playfield 600x408 inside a 10px-inset rounded panel. Assume ~97MB RAM total, no GPU/browser/WebGL, memory budget for the app < 10MB RSS.
2. **Write the brief + scene description.** Capture genre/style/setting/core loop/controls/win-lose/levels in `scenes/<game>.json` using `schemas/game-scene-v1.schema.json`. Keep the scene declarative; runtime code must not parse JSON on device (AOT/static Rust data preferred).
3. **Split pure logic from rendering and platform.**
   - `crates/<game>-core`: pure deterministic Rust rules/physics; no LVGL/hardware imports; fixed timestep; unit tests for core mechanics, collisions, scoring, level state, restart.
   - `crates/<game>-game/src/render.rs`: software pixel renderer into XRGB8888 buffer (or LVGL widgets for HUD).
   - `crates/<game>-game/src/ui.rs`: LVGL layout, canvas, overlay, buttons, touch event bridge.
   - `crates/<game>-game/src/main.rs`: DRM/evdev platform setup and main loop.
4. **Use one cohesive visual style.** Establish palette, hero silhouette, backdrop/playfield contrast, and HUD style before coding. Use bright focal hero, darker/lower-contrast backdrop, distinct material cues (wood/ice/stone), and generous contrast for touch targets.
5. **Implement touch controls for 5-inch screen.**
   - Primary touch targets ≥ 44px; drag/swipe thresholds ≤ 28px; process pointer moves immediately.
   - Provide clear onboarding overlay, restart, win/lose/next-level states.
   - Keep input latency under ~30ms by polling evdev at 8ms and rendering at ~30fps.
6. **Validate before deploying.**
   - Host: `source scripts/env-host.sh && cargo test -p <game>-core`
   - Cross: `source scripts/env-rk3506.sh && cargo build -p <game> --release --target armv7-unknown-linux-gnueabihf`
   - Device: deploy via ADB; confirm logs, process memory, visual snapshot / user playtest, and input events.
7. **Deliver.** Install under `/usr/bin/<game>` if persistent, provide run/restart script, document controls and verification evidence. Never leave two DRM master apps running; only one app can own `/dev/dri/card0` at a time.

## 3. Hard Gates

- **No browser/Node/Chromium/WebGL runtime on RK3506.** Do not generate HTML-only deliverables for device targets.
- **No unbounded memory/CPU.** Avoid full-screen per-pixel blur at high rate, large textures, heavy shadows, or multi-megabyte allocations; measure VmRSS.
- **No runtime JSON parsing requirement.** Scene JSON is design/validation input; compiled Rust or generated constants are the runtime source.
- **No device write actions without safety boundary.** UI emits typed commands; device/service layer checks permissions and interlocks.
- **No silent visual clipping.** Keep dynamic content inside the playfield with panel inset (10px) and do not clip edge cells; verify with a snapshot test that includes perimeter objects.
- **No untested deployment.** At minimum: core unit tests pass, cross build passes, app starts with clean log, and a visual/touch real-device check is recorded.

## 4. MCP Tools (`easyhmi-mcp`)

`easyhmi-mcp` is implemented in `mcp/` (registered in OpenCode as server `easyhmi`) and exposes:

`get_device_capabilities`, `list_components`, `validate_ui`, `inspect_ui`, `generate_ui`, `build_ui`, `run_simulator`, `capture_screenshot`, `run_ui_test`, `deploy_device`.

CLI fallback / underlying scripts:

| Concept | MCP tool | CLI / script |
| --- | --- | --- |
| Device capabilities | `get_device_capabilities` | `targets/rk3506/device-capability.json` |
| Validate schema/logic | `validate_ui` / `run_simulator` | `cargo test -p <game>-core`; JSON checks |
| Build target | `build_ui` | `scripts/build-*.sh` / `scripts/deploy-easyhmi-panel.sh` |
| Deploy device | `deploy_device` | `scripts/deploy-*.sh` |
| Screenshot/visual check | `capture_screenshot` | `generated/screenshots/*.png` |
| Hardware checks | `run_ui_test` | `./scripts/run-hw-probe.sh 30` / ADB checks |
| Unified launcher panel | `deploy_device(app="easyhmi-launcher")` | `/usr/bin/easyhmi-launcher` |

## 5. Final Answer Format

Summarize: what was built, controls, device install path, verification evidence (tests/build/memory/visual), known constraints, and one next-step suggestion. Keep provenance/license notes when adapting OpenGame assets or docs.
