# Third-Party Notices

EasyHMI Community Edition is licensed under Apache-2.0. It uses or references the following third-party projects; their licenses remain in effect for their respective code/assets:

| Component | License | Usage in EasyHMI |
| --- | --- | --- |
| OpenGame (`nexu-io/opengame`) | Apache-2.0 | Workflow/skill concepts and MCP tool pattern adaptation; no runtime code copied. See `agents/skills/easyhmi-game/PROVENANCE.md`. |
| LVGL 9.6.1 (vendored in `rs_lvgl_sys`) | MIT | Graphics library runtime |
| `rs_lvgl` / `rs_lvgl_sys` 0.19.1 | MIT | Rust bindings and vendored LVGL build |
| Montserrat fonts | SIL OFL 1.1 | LVGL built-in UI fonts |
| Rockchip Linux SDK / Buildroot toolchain | Respective Rockchip/Buildroot licenses | Kernel, DTB, sysroot and toolchain used for RK3506 builds |
| Rust crates (`bitflags`, `cty`, `pastey`, `cc`, `bindgen`, etc.) | MIT / Apache-2.0 / BSD | Build and runtime dependencies (see `Cargo.lock`) |
| Canvas design fonts (Instrument Sans, Instrument Serif, Geist Mono, Big Shoulders) | SIL OFL 1.1 | Used in architecture diagram rendering (documentation artifact) |
| FFmpeg 6.1.2 (minimal static build) | LGPL-2.1-or-later (no GPL components enabled) | H.264/MJPEG software decoding in `/usr/bin/easyhmi-video`; statically linked. Build configuration and relink scripts: `scripts/build-ffmpeg-arm.sh`, `scripts/build-video-player.sh`; source download: https://ffmpeg.org/releases/ffmpeg-6.1.2.tar.xz |
| Rockchip librga (Linux RGA2 userspace) | Rockchip vendor license (as shipped in SDK sysroot) | 2D YUV→RGB conversion and scaling in `/usr/bin/easyhmi-video`; dynamically linked `/usr/lib/librga.so.2` |
| libdrm | MIT | DRM/KMS dumb buffer and page flip (games, launcher, video player) |

If commercial modules incorporate additional third-party software, their notices must be collected in the corresponding commercial distribution package.
