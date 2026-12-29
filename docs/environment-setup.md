# EasyHMI 基础环境准备与配置记录

日期：2026-12-29  
目标：按 `EasyHMI_实施方案.md` 为 RK3506（ARM Cortex-A7 + Linux 6.1 + LVGL 9 + Rust）准备可用的主机端仿真与交叉编译基础环境。

## 1. 环境总览

| 项 | 结果 |
| --- | --- |
| 主机 | x86_64 Ubuntu 24.04，GCC 13.3 |
| Rust（开发/编译） | rustup stable `rustc 1.101.0` / `cargo 1.101.0`（`~/.cargo/bin`） |
| Rust 目标 | `x86_64-unknown-linux-gnu`、`armv7-unknown-linux-gnueabihf` |
| RK3506 交叉工具链 | Buildroot SDK GCC 12.4.0（`/opt/arm-buildroot-linux-gnueabihf_sdk-buildroot`） |
| RK3506 sysroot | glibc 2.38，含 libdrm 2.4.120、libevdev 1.13.1 |
| LVGL 方案 | 使用 `rs_lvgl 0.19.1` 内置 vendored LVGL 9.6.1（不链接 sysroot 中的 LVGL 8.4.0） |
| 主机端模拟依赖 | SDL2 2.30.0、libdrm 2.4.125、libevdev 1.13.1、libclang 18 |
| 验证状态 | PC SDL2 构建运行通过；ARMv7 交叉编译通过 |

## 2. 已完成的配置

### 2.1 Rust 工具链

SDK 自带的 `rustc` 位于 `/opt/arm-buildroot-linux-gnueabihf_sdk-buildroot/bin/rustc`，版本为 **1.74.1**，而方案首选的 `rs_lvgl` / `rs_lvgl_ui` 0.19.1 要求 **Rust >= 1.101**，因此已通过 rustup 在用户目录安装新版：

```text
~/.cargo/bin/rustc    1.101.0
~/.cargo/bin/cargo    1.101.0
~/.rustup/            已安装 armv7-unknown-linux-gnueabihf 标准库
```

并在 `~/.bashrc`、`~/.profile`、`~/.zshrc` 末尾加入：

```bash
if [ -f "$HOME/.cargo/env" ]; then
    . "$HOME/.cargo/env"
fi
```

新开终端后 `rustc`/`cargo` 默认使用新版 Rust；SDK 原 1.74.1 仍保留在 `/opt` 中未被改动。

### 2.2 主机端开发依赖（用户级本地前缀）

由于当前 `sudo` 需要密码，未修改系统 apt 包，而是用 `apt-get download` + `dpkg-deb -x` 把开发包头文件/链接/工具安装到用户级前缀：

```text
~/.local/opt/easyhmi-host-dev/
```

包含：
- `libsdl2-dev` 2.30.0（SDL2 头文件、`sdl2.pc`、适配本地前缀的 `sdl2-config`）
- `libdrm-dev` 2.4.125
- `libevdev-dev` 1.13.1
- `clang-18`、`libclang-18-dev`、`libclang-common-18-dev`（含 clang 资源头文件 `stddef.h` 等，供 bindgen 使用）

可通过 `scripts/setup-host-env.sh` 在其他机器/重装后复现；脚本幂等，已存在时直接跳过。

### 2.3 EasyHMI 工作区配置

已按方案目录规划创建 `easyhmi/` 工作区骨架：

```text
easyhmi/
├── .cargo/config.toml       # ARMv7 默认 linker 配置
├── Cargo.toml               # 空虚拟 workspace（resolver = "3"），后续添加 crates
├── scripts/
│   ├── env-host.sh          # source 后进入 PC 仿真端环境
│   ├── env-rk3506.sh        # source 后进入 RK3506 交叉编译环境
│   ├── setup-host-env.sh    # 主机端本地开发依赖安装/重建脚本
│   └── check-env.sh         # 环境自检脚本
├── targets/rk3506/          # RK3506 目标配置说明
├── docs/                    # 环境记录与本项目文档
├── crates/ schemas/ scenes/ assets/ examples/
├── agents/{skills,prompts}/ tests/{compiler,runtime,visual,hardware}/
└── generated/
```

关键配置：
- `.cargo/config.toml` 指定 `armv7-unknown-linux-gnueabihf` 的 linker 为 Buildroot 交叉 GCC。
- `scripts/env-rk3506.sh` 注入：
  - `CC/CXX/AR_armv7_unknown_linux_gnueabihf`
  - `CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_LINKER`
  - 交叉 `PKG_CONFIG_*` 指向 `/opt/.../sysroot`
  - `LIBCLANG_PATH` 与 `BINDGEN_EXTRA_CLANG_ARGS_armv7_unknown_linux_gnueabihf`（含 `--sysroot`、clang 资源目录、sysroot include）
- `scripts/env-host.sh` 注入本地 SDL2/DRM/evdev 的 `pkg-config` 路径、libclang 资源目录，并清理可能残留的交叉编译变量。

### 2.4 方案相关硬件/内核现状检查

基于 `kernel/.config` 与 `rk3506_linux6.1_bsp/` 检查：
- 显示：`CONFIG_DRM=y`、`CONFIG_DRM_ROCKCHIP=y`、`CONFIG_ROCKCHIP_VOP=y`、`CONFIG_DRM_DW_MIPI_DSI=y`、`CONFIG_DRM_PANEL_SIMPLE=y` 已启用。
- 输入：`CONFIG_INPUT_EVDEV=y`、`CONFIG_TOUCHSCREEN_GOODIX=y`、`CONFIG_TOUCHSCREEN_GSLX680_PAD=y`、`CONFIG_TOUCHSCREEN_GT1X=y` 已启用。
- 设备树包含 MIPI DSI 与 Goodix 触摸节点（`rk3506-iot-v10.dtsi`）。
- 预编译固件镜像名称含 `MIPI-1024x600`，但 ADB 真机实测为 5 寸屏 **800x480 @ 73.09Hz**（`DPI-1`），以实测为准。
- 已通过 ADB 完成真机 DRM 与触摸验证（板端 Linux 6.1.118、Buildroot 2024.02、3 核、97MB 内存）：Modeset + Dumb Buffer + Page Flip 73.0fps，Goodix 触摸 `/dev/input/event0` 完整可用；详见 `hardware-validation.md`。

## 3. 实测验证结果

使用临时 smoke 工程验证（未写入产品代码）：

### 3.1 PC 端 SDL2

- 依赖：`rs_lvgl = "0.19.1"`，feature `sim = ["rs_lvgl/sdl"]`
- 命令：`source scripts/env-host.sh && cargo build --features sim`
- 结果：编译通过，运行输出：

```text
rs_lvgl initialized: true
```

说明 `bindgen` + `cc` + `libSDL2` 链路可用，vendored LVGL 9.6.1 能在主机端编译运行。

### 3.2 RK3506 ARM 交叉编译

- 命令：`source scripts/env-rk3506.sh && cargo build --target armv7-unknown-linux-gnueabihf`
- 结果：编译通过，产物类型：

```text
ELF 32-bit LSB pie executable, ARM, EABI5 version 1 (SYSV),
dynamically linked, interpreter /lib/ld-linux-armhf.so.3, for GNU/Linux 3.2.0
```

说明 Rust + bindgen + Buildroot GCC + sysroot + vendored LVGL 9.6.1 的 ARMv7 交叉编译链路成立。

## 4. 已知差异与待办（进入阶段 0 前）

1. **LVGL 版本差异**：Buildroot sysroot 自带 `liblvgl.so` 是 **8.4.0**（`lvgl.pc` 也是 8.4.0），不符合方案的 LVGL 9 要求。当前方案使用 `rs_lvgl` 内置 vendored LVGL 9.6.1 编译，不需要链接 sysroot 的 `-llvgl`；后续不要误加 `lvgl` pkg-config 依赖。
2. **DRM/evdev 后端默认关闭**：`rs_lvgl_sys` 的 vendored `lv_conf.h` 默认 `LV_USE_LINUX_DRM 0`、`LV_USE_EVDEV 0`、`LV_USE_SDL 0`。阶段 0 需为 RK3506 目标准备自定义 `lv_conf.h`（`LVGL_CONFIG_PATH`）并接通 `libdrm`/`libevdev` 链接与显示/输入驱动注册；sysroot 中对应头文件和库已就绪。
3. **主机端依赖为用户级前缀**：环境变量由 `scripts/env-host.sh` 注入；如后续有 sudo 权限并想系统级安装，可执行 `sudo apt install libsdl2-dev libdrm-dev libevdev-dev clang libclang-dev pkg-config ninja-build cmake`，脚本仍兼容本地前缀。
4. **真机底层验证已完成**：已通过 ADB 验证 DRM connector（DPI-1 800x480@73.09Hz）、Dumb Buffer、Modeset、Page Flip（73.0fps）与 Goodix evdev 触摸；详见 `hardware-validation.md`。尚未接入 LVGL 9 的 DRM/evdev 后端页面。
5. **SDK 编译产物尚未生成**：`rk3506_linux6.1_bsp/build-iot/` 尚未执行 SDK 全量编译，后续如需重新出镜像需先按 SDK README 执行 `VANXOAK_CUSTOMER_NAME=iot` 流程。

## 5. 使用方式

```bash
cd /home/leon/workspace/rk3506/easyhmi

# 1) 环境自检
./scripts/check-env.sh

# 2) 主机端（PC Simulator / SDL2）
source scripts/env-host.sh
# 在 workspace 加入成员后使用：cargo build --features sim

# 3) RK3506 交叉编译
source scripts/env-rk3506.sh
# 在 workspace 加入成员后使用：cargo build --target armv7-unknown-linux-gnueabihf

# 4) 如需重建主机端本地依赖前缀
./scripts/setup-host-env.sh --force
```

> 注意：`rs_lvgl/sdl` 仅用于 PC 模拟器；RK3506 目标不要启用 SDL feature，后续建议在 workspace 中拆分 simulator 包与 target runtime 包，避免 feature 统一污染交叉构建。

## 6. 下一步建议（阶段 0 技术预研）

1. 建立并运行 `rs_lvgl` SDL2 最小页面 Demo，确认声明式 UI/事件/状态更新（对应方案 3.1）。
2. 为 RK3506 准备自定义 LVGL 9 `lv_conf.h` + DRM/evdev 接入，在已点亮验证的 800x480 DPI-1 显示和 Goodix event0 触摸上运行最小 LVGL 9 页面。
3. 使用已验证的 800x480 分辨率更新默认场景与设备能力描述。
4. 基于 `rs_lvgl_ui` / `lvgl-rust` / `lvgl-rust-sys` 做最小交叉编译与资源占用对照，形成 Binding 选型报告（注意板卡仅 97MB 内存）。
