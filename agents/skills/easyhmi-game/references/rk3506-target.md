# RK3506 Target Notes

Authoritative capability description: `targets/rk3506/device-capability.json`.

## Verified hardware profile
- SoC: Rockchip RK3506G (QFN128 Module V10 Board), 3× Cortex-A7 ARMv7, 97MB RAM total (no swap)
- OS: Buildroot 2024.02, kernel 6.1.118 (board) / 6.1.99 workspace source
- Display: DRM connector `DPI-1`, 800x480 @ 73.09Hz, CRTC 72, primary plane 58, XRGB8888; backlight max 255
- Touch: Goodix Capacitive TouchScreen, `/dev/input/event0`, ABS_X 0..799, ABS_Y 0..479, MT support
- No `/dev/fb*`, no browser/compositor; DRM Master is exclusive to one app at a time

## Toolchain & fonts
- Rust 1.101 via `~/.cargo/bin`; target `armv7-unknown-linux-gnueabihf`
- Cross GCC 12.4: `/opt/arm-buildroot-linux-gnueabihf_sdk-buildroot`
- Shared LVGL config: `targets/rk3506/lv_conf.h` (DRM Dumb Buffer FBDEV + EVDEV + XRGB8888 + Montserrat fonts 12..48)
- Workspace `.cargo/config.toml` sets `LVGL_CONFIG_PATH` to shared target config.

## Build / deploy pattern
```bash
source scripts/env-rk3506.sh
cargo test -p <game>-core    # host tests (also source env-host.sh)
cargo build -p <game> --release --target armv7-unknown-linux-gnueabihf
adb push target/armv7-unknown-linux-gnueabihf/release/<bin> /usr/bin/<name>
adb shell 'chmod +x /usr/bin/<name>; kill $(pidof <old>) 2>/dev/null; nohup /usr/bin/<name> >/tmp/<name>.log 2>&1 &'
```

## Constraints
- Keep per-frame cost low: 30fps software renderer; pre-render static backgrounds; avoid full-screen blur.
- Keep memory low: app RSS ~7MB observed for 600x408 canvas + LVGL DRM double buffer + fonts.
- Use ASCII/LVGL built-in Montserrat symbols; verify glyph rendering via snapshot.
- Panel layout validated: board panel 620x428 with canvas 600x408 inset 10px; sidebar 144x428; margins balanced in 800x480.
