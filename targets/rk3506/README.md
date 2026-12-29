# RK3506 目标配置

- SoC：Rockchip RK3506，CPU：ARM Cortex-A7（32 位 ARMv7，硬浮点 VFP/NEON）
- 内核：Linux 6.1.99（`kernel/` 与 SDK `kernel-6.1/`）
- 用户态：Buildroot，glibc 2.38
- 目标 Rust triple：`armv7-unknown-linux-gnueabihf`
- 交叉工具链：`/opt/arm-buildroot-linux-gnueabihf_sdk-buildroot`（GCC 12.4.0）
- sysroot：`/opt/arm-buildroot-linux-gnueabihf_sdk-buildroot/arm-buildroot-linux-gnueabihf/sysroot`
- 图形：LVGL 9.6.1（`rs_lvgl` vendored 编译；不要链接 sysroot 的 LVGL 8.4）
- 显示/输入：首选 DRM/KMS + evdev；内核已启用 `CONFIG_DRM_ROCKCHIP`、`CONFIG_ROCKCHIP_VOP`、`CONFIG_DRM_DW_MIPI_DSI`、`CONFIG_INPUT_EVDEV`、Goodix 触摸
- 首期显示分辨率：**已验证 800x480 @ 73.09Hz**（5 寸屏，DRM connector `DPI-1` / `card0-DPI-1`，CRTC 72，primary plane 58，格式 XR24/AR24 等）
- 触摸：**已验证 Goodix Capacitive TouchScreen，`/dev/input/event0`，ABS_X 0..799 / ABS_Y 0..479，支持单点与 MT 事件**
- 板端实测环境：Linux 6.1.118、Buildroot 2024.02、3 核 Cortex-A7、内存约 97MB（无 Swap）
- 验证记录：`../docs/hardware-validation.md`
- 环境入口：`source ../scripts/env-rk3506.sh`

注意：当前 SDK sysroot 的 `lvgl.pc` 是 LVGL 8.4.0，EasyHMI 目标为 LVGL 9.6，请使用 `rs_lvgl_sys` 内置的 LVGL 或单独交叉编译 LVGL 9。
