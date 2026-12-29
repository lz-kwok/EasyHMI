# Verification & Release Gates

OpenGame-style quality gates adapted to EasyHMI's local CLI/Hardware workflow.

## Gate 0 — Static / logic
- Scene JSON parses and satisfies the schema.
- Pure core crate unit tests pass on host: initial state, movement/physics, collisions, scoring, win/lose, restart/next level.
- No runtime dependency on browser, Node, network or cloud accounts.

## Gate 1 — Build
- `source scripts/env-rk3506.sh && cargo build -p <game> --release --target armv7-unknown-linux-gnueabihf`
- Strip release binary; confirm ARM ELF (`file`), size reasonable (< 5MB target).

## Gate 2 — Visual / layout
- Capture LVGL snapshot or verify on real screen for key states: intro overlay, gameplay with perimeter/corner entities, win overlay, fail overlay.
- Check no clipping at rounded panel corners/edges; 10px canvas inset preserved.
- Confirm no missing glyphs/symbols, no overflow in HUD, readable contrast.

## Gate 3 — Device / input / memory
- Deploy via ADB; ensure only one DRM master app runs (`kill` old game first).
- Start log clean (`/tmp/<game>.log`), process alive.
- Measure `VmRSS`/`VmSize` from `/proc/<pid>/status`; keep app RSS within ~10MB budget (hardware has ~97MB total).
- User/interactive validation: start, primary input, win/fail/restart flow; optional hardware probe for DRM/evdev.
- Record evidence in `docs/<game>.md` or `docs/hardware-validation.md`.

## Gate 4 — Delivery hygiene
- Install path documented (`/usr/bin/<game>`), launch/restart script provided, old versions stopped.
- Attribution/license notes for any adapted OpenGame skills/templates/assets.
- Report verified vs unverified items honestly.
