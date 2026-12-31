# EasyHMI

**AI-Native Embedded HMI Framework — 从对话到芯片的嵌入式界面开发框架**

[![License](https://img.shields.io/badge/License-Apache%202.0-green.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.101-orange.svg)](https://www.rust-lang.org/)
[![LVGL](https://img.shields.io/badge/LVGL-9.6.1-blue.svg)](https://lvgl.io/)
[![Target](https://img.shields.io/badge/Target-RK3506%20%7C%20ARMv7-red.svg)](#硬件平台)
[![MCP](https://img.shields.io/badge/MCP-easyhmi--mcp-purple.svg)](mcp/README.md)
[![Hardware](https://img.shields.io/badge/Verified-RK3506%205--inch%20DRM%2Fevdev-brightgreen.svg)](docs/hardware-validation.md)

EasyHMI 是一个面向嵌入式设备的 AI-Native HMI 开发框架：首期目标平台为 **RK3506 + Linux + LVGL 9.6 + Rust**。它把设备能力描述、声明式场景 DSL、纯逻辑/确定性仿真、LVGL 原生运行时、PC 仿真、真机 DRM/evdev 部署、截图验证和 MCP/Agent 工具串成一条可工作的端到端链路。

当前仓库已包含一个可直接开机显示的 **双页 EasyHMI 项目桌面启动器**：支持左右滑动切换页面，第 1 页为 15 个与当前项目功能对应的应用图标与 RK3506 设备徽标，第 2 页为 Boot Profile / MCP Tools 两个项目小组件与 7 个平台工具应用，两页共享底部 5 图标 Dock 与三键导航栏。第 1 页可直接启动 **PUMP HMI**（`/usr/bin/pump-hmi`）、**NEON SNAKE**、**ANGRY BIRDS** 与 **VIDEO**（先打开 TF 卡视频文件列表，再启动独立播放器 `/usr/bin/easyhmi-video <文件路径>`，支持 H.264/MJPEG 720P30 软解 + RGA 缩放 + DRM 全屏输出）；其余图标进入 Studio、Sim Lab、AI MCP、Quick Boot、Scenarios、Device Model、Logic IR、Fieldbus、System、Docs、About、Templates、Projects、Tests、Deploy、Boot Log、Schemas、Diagnostics 等项目模块说明页。并通过 `easyhmi-mcp` 向 OpenCode / OpenGame 等 MCP 宿主开放 14 个开发和设备工具。

![EasyHMI 技术架构图](easyhmi-architecture.png)

> 浅色架构图设计哲学见 `architecture-design-philosophy.md`（Porcelain Strata）。

## 项目简介

- **平台**：Rockchip RK3506G（3× Cortex-A7，ARMv7 hardfloat，97MB RAM，无 GPU/浏览器）
- **显示/输入**：DRM/KMS（Dumb Buffer + Atomic KMS，800×480 @ 73.09Hz）+ evdev Goodix 触摸屏
- **界面栈**：LVGL 9.6.1（`rs_lvgl 0.19.1` vendored）+ 自研软件像素渲染器
- **语言与构建**：Rust 1.101（`armv7-unknown-linux-gnueabihf`）+ Buildroot GCC 12.4 sysroot
- **AI 接口**：`easyhmi-mcp`（stdio JSON-RPC，14 个工具）+ `easyhmi-game` Agent Skill
- **开箱即用**：`/etc/init.d/S00easyhmi-launcher`（指向 `S99easyhmi-launcher`）优先开机自启模拟 Android 桌面，上电到桌面首次显示约 1.19s；原厂 `rk_demo` LVGL Demo 已注释禁用

## 功能特性

- ✅ **双页项目桌面启动器**：800×480 两页桌面，支持左右滑动切页（拖动跟手 + 190ms ease-out 回弹动画 + 首尾页阻尼）；第 1 页为 15 个项目功能图标（PUMP HMI、STUDIO、SIM LAB、AI MCP、NEON SNAKE、ANGRY BIRDS、VIDEO、QUICK BOOT、SCENARIOS、DEVICE MODEL、LOGIC IR、FIELDBUS、SYSTEM、DOCS、ABOUT）+ RK3506G 设备徽标；第 2 页为 Boot Profile（1.19s / Kernel 6.1.99 / UBI fastmap / C boot helper）与 MCP Tools（14 tools / 12 scenarios / 8 crates）项目小组件 + 7 个平台工具应用（TEMPLATES、SCHEMAS、PROJECTS、TESTS、DEPLOY、BOOT LOG、DIAGNOSTICS）；两页共享底部 5 图标 Dock（Pump HMI、Studio、Sim Lab、Video、Docs）与三键导航栏；旧版 Calendar/Calculator 等小应用仍保留在 `EASYHMI_VIEW` 调试快照路径中用于向后兼容
- ✅ **视频文件列表 + 独立播放器（easyhmi-video）**：桌面点击 **Video** 先进入启动器内的视频文件列表（递归扫描 `/mnt/sdcard/video` 与 TF 卡根目录，显示文件名、相对路径、大小，每页 5 项支持翻页，空列表有提示）；点击文件后以该路径启动 `/usr/bin/easyhmi-video`，播放结束/退出后回到文件列表；播放中触摸唤出底部控制条（3 秒自动隐藏）：**Back 返回文件列表、HOME 直接返回桌面、中央按钮暂停/继续播放**，暂停时显示 `PAUSED` 徽标且画面定格，继续后音画时间线顺延不丢帧；最小 FFmpeg 6.1.2 软解（H.264/MJPEG，无 VPU）+ RGA YUV420P→BGRA8888/720P→800×450 等比缩放 + DRM 双缓冲异步 Page Flip；H.264 Baseline/Main/MJPEG 720P30 实测 0 丢帧，720P60 与 1080P 不支持（播放器拒绝 >1280×720）；当前板卡无声卡，仅视频
- ✅ **NEON SNAKE 霓虹贪吃蛇**：滑动/方向键控制、随机障碍物、脉冲能量食物、粒子/冲击波、暂停/重开、最高分持久化
- ✅ **ANGRY BIRDS 愤怒的小鸟**：3 关（木/冰/石结构）、拖拽弹弓 + 实时弹道预览、120Hz 固定步长物理、可破坏方块/绿猪、木屑/冰晶/石屑/粒子与冲击波、RESTART/MENU、关卡推进与失败重试
- ✅ **确定性纯逻辑核心**：`snake-core` / `angry-core` 无 LVGL/硬件依赖，主机单元测试各 10 个，共 20 个通过
- ✅ **DRM/KMS + evdev 真机链路**：LVGL 内置 Linux DRM FBDEV（Dumb Buffer）与 evdev 后端，800×480 验证通过；运行内存 VmRSS 约 4.9–7.2MB
- ✅ **声明式契约**：`device-capability.json`、`game-scene-v1` JSON DSL、JSON Schema 与 `validate_ui` / `inspect_ui` / `generate_ui`
- ✅ **设备语义模型与 IR**：`device-model-v1` / `logic-model-v1` / `scene-v1` / `ir-v1` Schema，`device-model` / `easyhmi-ir` / `easyhmi-compiler` / `easyhmi-runtime-core` / `easyhmi-sim`，PC 与 RK3506 共享同一运行核心
- ✅ **工业 RTU 垂直切片**：`examples/pump_rtu` 泵控制器工程（设备模型、状态机逻辑、场景、启动停止、超压、参数越界、通信丢失、报警恢复场景），PC 仿真回放与 RK3506 真机 `pump-hmi` 均通过
- ✅ **阶段 2 确定性仿真**：Modbus RTU/TCP + 本地 DI/DO + CAN + ADC/PWM 虚拟适配、超时/丢包/CRC/连接拒绝/离线/总线关闭/传感器噪声/看门狗重启故障注入、录制/回放差异定位、真机采集回放与覆盖率报告，详见 `docs/stage2-simulation.md`
- ✅ **Studio MVP**：零依赖本地 Web 工程工作流（Project / Device / Scene / Logic / Simulator / Deploy）、模板新建工程、属性级联重命名、校验/编译/仿真/真机部署与恢复桌面，详见 `docs/studio-mvp.md`
- ✅ **easyhmi-mcp 工具链**：设备能力、组件列表、场景校验/检查/生成、交叉构建、确定性仿真、ADB 快照、硬件测试、一键部署
- ✅ **Agent Skill**：`easyhmi-game`（参考 OpenGame 工作流，包含 brief / 3C / Game Feel / 风格 / 验证门禁 / RK3506 目标说明）
- ✅ **硬件验证**：DRM connector `DPI-1` 800×480@73.09Hz、Dumb Buffer/Page Flip 3286 帧 @73fps、Goodix 触摸 17 次按下/200 条事件
- ✅ **开机自启**：项目面板替代原厂 LVGL demo 自动启动；已通过真机重启验证

## 技术架构

EasyHMI 分为 5 层，详见架构图 `easyhmi-architecture.png`：

```text
┌────────────────────────────────────────────────────────────┐
│ 01 AGENT INTERFACE                                         │
│    OpenCode / OpenGame / MCP Hosts → easyhmi-mcp (14 tools)│
│    Agent Skill: easyhmi-game                               │
├────────────────────────────────────────────────────────────┤
│ 02 DECLARATIVE CONTRACTS                                   │
│    Device/Logic/Scene/IR v1 · schemas/ · examples/pump_rtu │
├────────────────────────────────────────────────────────────┤
│ 03 RUST WORKSPACE                                          │
│    Pure Logic Cores → Software Renderers → LVGL 9.6 UI     │
│    → Apps / Launcher (Android-style home + 2 games)        │
├────────────────────────────────────────────────────────────┤
│ 04 PLATFORM BRIDGE                                         │
│    DRM/KMS · Dumb Buffer · Page Flip · evdev · 8ms poll    │
│    ADB deploy · LVGL snapshot                              │
├────────────────────────────────────────────────────────────┤
│ 05 RK3506 SILICON                                         │
│    3× Cortex-A7 · 97MB · Linux 6.1.118 · Buildroot 2024.02 │
│    800×480 DPI-1 · Goodix /dev/input/event0 · S99 autostart│
└────────────────────────────────────────────────────────────┘
```

### 代码分层

```text
crates/
├── snake-core/       纯贪吃蛇规则（无依赖，10 单测）
├── snake-game/       NEON SNAKE：render.rs 软件像素渲染 + ui.rs LVGL + main.rs DRM/evdev
├── angry-core/       纯物理/关卡逻辑（固定 120Hz，10 单测）
├── angry-game/       ANGRY BIRDS：render.rs + ui.rs + main.rs
└── launcher/         模拟 Android 桌面：壁纸/图标/Dock 软件渲染 + LVGL 文本/触摸层 + 子进程切换
```

## 技术栈

| 类别 | 技术 |
| --- | --- |
| 编程语言 | Rust 1.101（edition 2024）+ Python 3（MCP Server）+ Shell |
| 图形框架 | LVGL 9.6.1（`rs_lvgl 0.19.1` / `rs_lvgl_sys` vendored） |
| 显示/输入 | Linux DRM/KMS（libdrm 2.4.120，Dumb Buffer / Atomic KMS）+ Linux evdev |
| 交叉工具链 | Buildroot SDK GCC 12.4.0（`/opt/arm-buildroot-linux-gnueabihf_sdk-buildroot`） |
| 主机依赖 | SDL2 2.30 / libdrm / libevdev / clang-18 / libclang（用于主机仿真与 bindgen） |
| Agent/MCP | MCP stdio JSON-RPC（Python 标准库实现）、OpenCode 配置、OpenGame Skill 风格 |
| Schema | JSON Schema Draft 2020-12（`device-capability` / `game-scene-v1` / `device-model-v1` / `logic-model-v1` / `scene-v1` / `ir-v1` / `project-v1`） |
| 硬件目标 | RK3506G、3× Cortex-A7、97MB RAM、800×480 5 寸屏、Goodix 触摸 |

## 硬件平台

| 项目 | 实测规格 |
| --- | --- |
| SoC | Rockchip RK3506G（QFN128 Module V10 Board） |
| CPU | ARMv7 Processor rev 5，3 核 Cortex-A7，hardfloat |
| 内存 | 97MB RAM，无 Swap（应用预算 VmRSS < 10MB） |
| OS | Buildroot 2024.02，Linux 6.1.118 |
| 显示 | DRM `/dev/dri/card0`，connector `DPI-1`，`800x480 @ 73.09Hz`，CRTC 72，plane 58，XRGB8888 |
| 触摸 | Goodix Capacitive TouchScreen，`/dev/input/event0`，ABS_X 0..799，ABS_Y 0..479 |
| 背光 | `/sys/class/backlight/backlight`，最大 255 |
| 部署 | ADB（root），应用安装到 `/usr/bin`，rootfs 可写（UBIFS） |

> 注意：同一时刻只允许一个 DRM Master 应用运行；启动器会先释放 DRM 再运行游戏，游戏 MENU 退出后重新获得 DRM 回到桌面。

## 环境要求

### 主机（开发机）

- Linux x86_64（Ubuntu 24.04 已验证）
- Rust 1.101 + rustup target `armv7-unknown-linux-gnueabihf`（通过 rustup 安装到 `~/.cargo/bin`）
- Buildroot SDK 工具链 `/opt/arm-buildroot-linux-gnueabihf_sdk-buildroot`（GCC 12.4 + sysroot glibc 2.38）
- 主机端开发依赖（用户级前缀 `~/.local/opt/easyhmi-host-dev`）：SDL2、libdrm、libevdev、clang-18/libclang
- Python 3.12（`/usr/bin/python3`，运行 `easyhmi-mcp`）
- ADB（用于部署 RK3506）

### 目标板

- RK3506G + 800×480 5 寸触摸屏，已启动 Linux 并开启 ADB
- 预置安装：`/usr/bin/easyhmi-launcher`、`/usr/bin/neon-snake`、`/usr/bin/angry-birds`

## 快速开始

```bash
cd /home/leon/workspace/rk3506/easyhmi

# 1) 环境自检
./scripts/check-env.sh

# 2) 主机端纯逻辑测试
source scripts/env-host.sh
cargo test -p snake-core -p angry-core     # 20 passed

# 3) 交叉编译 RK3506 release
source scripts/env-rk3506.sh
cargo build --release --target armv7-unknown-linux-gnueabihf

# 4) 一键部署模拟 Android 桌面 + 两个游戏（停止旧 DRM 应用并启动桌面）
./scripts/deploy-easyhmi-panel.sh

# 5) 单独部署某个应用
./scripts/deploy-neon-snake.sh
./scripts/deploy-angry-birds.sh

# 6) 硬件 DRM/触摸探针
./scripts/run-hw-probe.sh 30

# 7) MCP 服务
./mcp/easyhmi-mcp
opencode mcp list        # 应显示 ✓ easyhmi connected
```

### 环境脚本说明

| 脚本 | 作用 |
| --- | --- |
| `scripts/env-host.sh` | PC 仿真环境：rustup Rust 1.101、本地 SDL2/libdrm/libevdev、pkg-config、libclang |
| `scripts/env-rk3506.sh` | 交叉编译环境：GCC 12.4、`CC/CXX/AR_armv7_unknown_linux_gnueabihf`、sysroot pkg-config、libclang sysroot 参数 |
| `scripts/check-env.sh` | 检查 Rust/交叉工具链/头文件/内核 DRM/touch 支撑 |
| `scripts/setup-host-env.sh` | 重建用户级主机开发依赖前缀（无需 root） |
| `scripts/build-*.sh` | 构建贪吃蛇/愤怒小鸟/release 并 strip |
| `scripts/deploy-*.sh` | 通过 ADB 推送、停止旧应用、启动并查看日志/内存 |
| `scripts/deploy-easyhmi-panel.sh` | 部署桌面启动器 + 两个游戏到 `/usr/bin` 并启动 |
| `scripts/run-hw-probe.sh` | 运行 C 硬件探针（DRM Dumb Buffer/Modeset/PageFlip + evdev 触摸） |

## 应用与游戏

### 模拟 Android 桌面启动器（easyhmi-launcher）

- 可执行文件：`/usr/bin/easyhmi-launcher`；源码：`crates/launcher`（`render.rs` 软件像素渲染、`ui.rs` 手势/屏幕状态机、`calc.rs` 计算器、`calendar.rs` 日历）
- 双页 800×480 项目桌面：
  - **第 1 页（首页）**：状态栏（9:41 / 信号 / Wi-Fi / 电池）、搜索栏 “Search EasyHMI tools & docs”、RK3506G / EasyHMI Edge 设备徽标、15 个项目图标：**PUMP HMI**（启动 `/usr/bin/pump-hmi`）、**STUDIO**、**SIM LAB**、**AI MCP**、**NEON SNAKE**、**ANGRY BIRDS**、**VIDEO**、**QUICK BOOT**、**SCENARIOS**、**DEVICE MODEL**、**LOGIC IR**、**FIELDBUS**、**SYSTEM**、**DOCS**、**ABOUT**
  - **第 2 页（Platform & tools）**：向左滑动进入；Boot Profile 小组件（`1.19s` / `BOOT` / `POWER-ON` / Kernel 6.1.99 / UBI fastmap / C boot helper）、MCP Tools 小组件（`14` tools / `12 scenarios | 8 crates` / Rust + LVGL 9.6）、7 个平台工具应用（TEMPLATES、SCHEMAS、PROJECTS、TESTS、DEPLOY、BOOT LOG、DIAGNOSTICS）
  - 两页共享底部 5 图标 Dock（Pump HMI、Studio、Sim Lab、Video、Docs）与三键导航栏（返回/主页/多任务）；页面指示点实时反映当前页
- 屏幕滑动切换：在桌面任意区域左右滑动即可拖动页面，松手超过 92px 阈值翻页，带 190ms ease-out 回弹动画与首尾页阻尼；滑动过程中不触发图标点击
- 返回桌面：所有内置应用页与视频列表右上角均提供显式 **HOME** 按钮（底部三键导航 Home 同样可用）；`pump-hmi` 顶部新增 **HOME** 按钮退出并返回桌面；视频播放器 OSD 新增 **HOME**（直接回桌面）/ **BACK**（回视频列表）；NEON SNAKE / ANGRY BIRDS 通过 **MENU** 返回桌面
- 项目模块应用（点击图标进入，带应用栏返回键与底部三键导航，统一展示项目真实能力、文档/路径与当前指标，不再使用 Phone/Email/Chrome 等占位社交应用）：
  - **Pump HMI**：真实启动 `/usr/bin/pump-hmi` 工业 RTU 泵控制器，退出后自动回到桌面原页
  - **Studio / Sim Lab / AI MCP**：Studio 六工作区、Modbus RTU/TCP + CAN + ADC/PWM 仿真与故障注入、14 个 MCP 工具和 12 个场景说明
  - **Quick Boot / Boot Log / Diagnostics / Tests / Deploy**：1.19s 启动优化拆解、录制回放/覆盖率、38/38 验证套件与部署链路说明
  - **Device Model / Logic IR / Fieldbus / Schemas / Templates / Projects**：Device/Logic/Scene/IR Schema、状态机、Modbus/CAN/DI-DO/ADC-PWM、模板与开放工程文件说明
  - **System / Docs / About**：RK3506G + Linux 6.1.99 + Rust + LVGL 9.6 基线、项目文档索引与框架介绍
  - **Video**：打开启动器内的 **TF card videos** 文件列表（显示文件名、相对路径与大小，每页 5 项，>5 项显示 `<` / `>` 翻页）；点击文件后释放 DRM 并运行 `/usr/bin/easyhmi-video <文件路径>`；EOF/触摸退出后重新扫描并回到文件列表，列表返回键/Home 回到桌面
  - **NEON SNAKE / ANGRY BIRDS**：游戏内 **MENU** 退出后自动回到桌面
- 向后兼容：旧版 Calendar/Calculator/Clock/Weather/Notes/Music/Settings/Recorder/Files/Maps 等小应用不再出现在桌面，但仍保留在源码与 `EASYHMI_VIEW` 快照调试路径中
- 内存：桌面 VmRSS ≈ 6.5 MiB（当前双页项目桌面实测）；性能负荷实测见 `docs/launcher-performance.md`

![EasyHMI 项目桌面首页（easyhmi-launcher）](generated/screenshots/easyhmi-launcher.png)

![Platform & tools 第二页](generated/screenshots/easyhmi-home-tools.png)

![Studio 项目模块页示例](generated/screenshots/easyhmi-studio-app.png)

### 视频播放器（easyhmi-video）

- 可执行文件：`/usr/bin/easyhmi-video`；源码：`native/video-player/main.c`；入口：桌面第 2 页 **Video** 图标 → 视频文件列表 → 点击文件
- 播放控制（OSD）：播放中触摸屏幕唤出底部半透明控制条（首次播放自动显示 3 秒，之后触摸唤出、3 秒无操作自动隐藏）；左侧 **BACK** 药丸按钮退出播放并返回上一层文件列表；中央圆形按钮切换 **暂停 / 继续**（暂停时中心显示播放三角、顶部显示 `PAUSED` 徽标、画面定格；再次点击继续并按暂停时长顺延 PTS，不产生丢帧雪崩）；控制条含进度条与 `当前时间 / 总时长`；`--dump-osd` / `--dump-paused` 可导出控制条/暂停状态截图
- 文件列表（启动器内 `Screen::VideoList`）：扫描 `/mnt/sdcard/video`（递归）及 `/mnt/sdcard` 根目录下 `.mp4/.m4v/.mov/.mkv/.avi/.mjpeg/.mjpg/.h264`；每行显示文件名 + 相对路径 + 文件大小；当前 TF 卡 5 个视频（用户视频 + test 子目录 4 个测试片源）；支持翻页与空列表提示；点击行后把绝对路径作为参数传给播放器，播放结束自动回到该列表
- 列表截图：`generated/screenshots/easyhmi-video-list.png`；播放控制条截图：`generated/screenshots/video-controls.png`；暂停状态截图：`generated/screenshots/video-paused.png`
- 管路：TF 卡视频 → FFmpeg 6.1.2 最小静态库（仅 H.264/MJPEG 软解 + mov/matroska/avi/mjpeg/h264 解复用）→ yuv420p 打包到 CMA dma-buf → RGA `improcess` 转 BGRA8888 并 1280×720→800×450 等比缩放（上下 15px 黑边）→ DRM dumb buffer 双缓冲 + Page Flip
- 硬件事实：RK3506 无 VPU/硬件视频解码，只有 RGA2；RGA 无 IOMMU，必须使用 `/dev/dma_heap/linux,cma` 物理连续缓冲
- TF 卡：`/dev/mmcblk0p1`（约 14.8GiB FAT32）挂载 `/mnt/sdcard`，测试片源位于 `/mnt/sdcard/video/`
- 播放器参数：`--loop`、`--touch-exit`、`--no-sync`、`--threads N`（默认 2）、`--frames N`、`--dump FILE.ppm`、`--list`；也可直接传文件路径；无参数时仍兼容自动发现 `/mnt/sdcard/video` 或 `/mnt/sdcard` 下首个视频（命令行模式）
- 安全限制：编码仅启用 H.264/MJPEG；分辨率 >1280×720 在初始化解码/DRM 前直接拒绝，避免 97MB 内存板卡 OOM
- 实测同步播放（默认 2 线程）：
  - H.264 Baseline 720P30 1.5Mbps：240/240 帧，0 丢帧，avg 29.94fps，CPU 85.7% 单核，RSS 20–21MB
  - H.264 Main 720P30 2.5Mbps：240/240 帧，0 丢帧，avg 29.83fps
  - MJPEG 720P30 9.8Mbps：240/240 帧，0 丢帧，avg 29.99fps
  - H.264 High 720P30 4Mbps：240/240 帧，0 丢帧，avg 29.83fps（CPU 142.2% 单核，RSS 24–27MB，余量较小）
  - 720P60：仅约 42fps 吞吐，实时播放大量丢帧，不支持；1080P：RGA 失败且内存风险高，不支持
- 真实视频转码验证：`qiaohuanxin-2137766029053010377-01.mp4`（1920×1080 High + AAC，75.08s）→ `qiaohuanxin_720p30.mp4`（1280×720 Constrained Baseline 1.55Mbps，无音轨，14.5MB）放于 TF `/mnt/sdcard/video/`；从桌面 Video 图标进入列表、点击第 1 行完整播放 2252/2252 帧、0 丢帧、avg 29.98fps，EOF 后返回文件列表；播放控制真机验证：暂停约 3.4s 后继续、再点 BACK 返回文件列表（`decoded=144 displayed=142 dropped=1 paused_ms=3403`，播放器退出后 `restored video list`）；test 子目录测试片源（Baseline 8s、High 4M 8s）也各 0 丢帧并返回列表
- 音频：当前内核/设备树无声卡（`/proc/asound/cards` = `no soundcards`），本次仅实现视频；音频需先补齐 codec 驱动与 ALSA
- 构建/部署：`scripts/build-ffmpeg-arm.sh` → `scripts/build-video-player.sh` → `scripts/deploy-video-player.sh`；`scripts/gen-video-test-assets.sh --push` 生成并推送测试片源；`scripts/deploy-easyhmi-panel.sh` 一并部署播放器
- 详细记录：`docs/video-playback.md`；原始数据：`docs/perf/rk3506-video-perf.json`

![Video 文件列表](generated/screenshots/easyhmi-video-list.png)

| 播放控制条（播放中） | 暂停状态（PAUSED） |
| --- | --- |
| ![播放控制条](generated/screenshots/video-controls.png) | ![暂停状态](generated/screenshots/video-paused.png) |

![720P H.264 解码首帧（RGA 缩放输出到 800×480）](generated/screenshots/video-720p.png)

### NEON SNAKE（霓虹贪吃蛇）

- 可执行文件：`/usr/bin/neon-snake`；源码：`crates/snake-core` + `crates/snake-game`
- 操作：棋盘滑动 / 右侧 D-pad 转向；中央键暂停/继续/重开；**MENU** 返回桌面
- 玩法：随机障碍物、脉冲能量食物、碰撞 Game Over、最高分保存 `/root/.neon_snake_best`
- 详情：`docs/neon-snake.md`

![NEON SNAKE 真机游戏画面](generated/screenshots/neon-snake-play.png)

### ANGRY BIRDS: SLINGSHOT STRIKE（愤怒的小鸟）

- 可执行文件：`/usr/bin/angry-birds`；源码：`crates/angry-core` + `crates/angry-game`
- 3 关：Woodland Outpost → Ice Fortress → Stone Citadel
- 操作：按住红鸟向后拖拽瞄准（实时轨迹点），松手发射；**RESTART** 重开；**MENU** 返回桌面
- 物理：固定 120Hz，重力 900 px/s²，最大拖拽 64px，发射系数 9.2；木/冰/石可破坏；绿猪目标
- 详情：`docs/angry-birds.md`

![ANGRY BIRDS 拖拽瞄准画面](generated/screenshots/angry-birds-drag.png)

## MCP 工具（easyhmi-mcp）

实现：`mcp/easyhmi_mcp.py`（仅 Python 标准库），启动包装：`mcp/easyhmi-mcp`。已注册到 OpenCode 全局和项目配置（`opencode.json`、`~/.config/opencode/opencode.json`）。

| 工具 | 功能 |
| --- | --- |
| `get_device_capabilities` | 返回 RK3506 设备能力（显示/触摸/内存/工具链/部署约束） |
| `list_components` | 列出 apps/cores/projects/scenes/schemas/skills/LVGL 组件 |
| `validate_ui` | 校验 scene JSON（字段/布局/物理/关卡/材质/设备分辨率） |
| `inspect_ui` | 输出 scene 结构、风格、物理、关卡、实体摘要 |
| `generate_ui` | 生成 `scenes/<id>.json` 模板并自动校验 |
| `build_ui` | 构建游戏/面板/`pump-hmi`（RK3506 release 自动 strip）或 host core |
| `run_simulator` | 运行 `snake-core`/`angry-core` 确定性测试，返回 passed/failed |
| `capture_screenshot` | ADB 运行 LVGL 快照并转 PNG 到 `generated/screenshots/`（支持 launcher / 游戏 / `pump-hmi`），默认恢复桌面；启动器支持 `view`（`page1`/`calendar`/`calculator` 等）与 `qa_taps` 回放点击/滑动 |
| `run_ui_test` | `core` / `project` / `protocol` / `conformance` / `hardware` / `all` 验证套件（12 场景回放、Modbus/IO/CAN/ADC/PWM/故障仿真报告与录制回放、PC/真机一致性及真机录制回放、ADB、DRM、触摸、进程、日志） |
| `deploy_device` | 调用白名单部署脚本推送并启动应用（含 `pump-hmi`），检查进程/日志/内存 |
| `validate_project` | 校验设备工程（Device + Logic + Scene + Project）：Schema 版本、引用、条件、绑定、命令与动作 |
| `compile_project` | 校验并编译设备工程为平台无关 IR v1（`examples/pump_rtu/generated/ir.json`） |
| `run_behavior_sim` | 运行确定性行为场景（命令、属性、定时器、报警、Modbus RTU/TCP、本地 DI/DO、CAN、ADC/PWM、传感器噪声、看门狗重启与故障注入） |
| `run_replay_test` | 同一场景运行两次并比对快照，验证确定性回放 |

详细说明与配置示例见 `mcp/README.md`。

```json
{
  "mcp": {
    "servers": {
      "easyhmi": {
        "type": "local",
        "command": ["/usr/bin/python3", "/home/leon/workspace/rk3506/easyhmi/mcp/easyhmi_mcp.py"]
      }
    }
  }
}
```

## AI 工作流与 OpenGame 融合

- **第一步（已完成）**：建立 `agents/skills/easyhmi-game/`（SKILL + 6 份 references + PROVENANCE）、`targets/rk3506/device-capability.json`、`schemas/`、`scenes/angry_birds.json`，详见 `docs/opengame-fusion-step1.md`
- **第二步（已完成）**：实现 `easyhmi-mcp` 10 个工具并注册 OpenCode；模拟 Android 桌面启动器接入，详见 `docs/opengame-fusion-step2.md`
- **后续**：正式 UI DSL → Rust/LVGL 代码生成器、脚本化交互 playtest、OpenGame Studio 调用 EasyHMI MCP 的端到端 AI 闭环

> OpenGame 借鉴仅限工作流/技能概念和验证门禁，不包含其浏览器运行时或模板源码；归属见 `agents/skills/easyhmi-game/PROVENANCE.md`。

## 开机自启动配置

板端已配置开机自动启动模拟 Android 桌面，并禁用原厂 LVGL demo：

- `/etc/init.d/S99easyhmi-launcher`：启动 `/usr/bin/easyhmi-launcher`，日志 `/tmp/easyhmi-launcher.log`
- 新增 `/etc/init.d/S00easyhmi-launcher -> S99easyhmi-launcher`：开机最先启动桌面，等待 UI ready 后再继续其他服务
- 快速启动优化（`S00usbdevice.sh`、wifibt 后台化、`sysctl printk` 降噪）：见 `docs/boot-optimization.md`，部署脚本 `scripts/deploy-fast-boot.sh`
- 原 `/etc/init.d/pre_init/S10lv_demo`：`rk_demo &` 与 `sleep 1` 已注释
- 原始脚本备份：`/root/S10lv_demo.original`

```bash
# 管理自启动服务
adb shell /etc/init.d/S99easyhmi-launcher stop
adb shell /etc/init.d/S99easyhmi-launcher start
adb shell /etc/init.d/S99easyhmi-launcher restart
```

重启验证结果：`rk_demo` 未启动，`/usr/bin/easyhmi-launcher` 自动运行，DRM 800×480 `connected/enabled`，日志输出 `EASYHMI LAUNCHER Android-style home ready`。

## 验证与证据

| 验证项 | 结果 | 记录 |
| --- | --- | --- |
| `snake-core` 单测 | 10 passed | `docs/neon-snake.md` |
| `angry-core` 单测 | 10 passed | `docs/angry-birds.md` |
| DRM Modeset/Dumb Buffer/PageFlip | 3286 帧 / 45s ≈ 73.0fps | `docs/hardware-validation.md` |
| Goodix evdev 触摸 | 17 次按下 / 200 条事件，0..799 / 0..479 | `docs/hardware-validation.md` |
| 桌面/项目模块/游戏真机体验 | 双页滑动切页、项目桌面图标/小组件/Studio 模块页快照通过；桌面点击游戏图标启动、游戏内 MENU 返回桌面通过；旧版小应用与模拟应用页快照兼容保留 | `generated/screenshots/easyhmi-launcher.png` / `easyhmi-home-tools.png` / `easyhmi-studio-app.png` |
| LVGL 快照 | `generated/screenshots/*.png` | `easyhmi-launcher` / `easyhmi-home-tools` / `easyhmi-studio-app` / `easyhmi-calendar` / `easyhmi-calculator` / `neon-snake-play` / `angry-birds-drag` |
| 启动器性能负荷 | 待机 0.60% 单核；连续滑页 28.25%/峰值 47.46%；计算器连续输入 44.82%/峰值 69.93%（约 5.3 次/秒）；冷启动就绪 0.49–0.54s；SoC 最高 45.6°C | `docs/launcher-performance.md` |
| 视频播放（720P30） | H.264 Baseline/Main、MJPEG、High 4Mbps 均 0 丢帧；720P60/1080P 不支持；播放器接管 DRM 并在 EOF 后恢复桌面第 2 页（连续两次验证） | `docs/video-playback.md` |
| 运行内存 | 桌面 VmRSS 约 9.2–9.3 MiB（9,372–9,480 KiB，单线程）；视频播放 RSS 20–27MB（2 线程）；游戏约 6.7–7.5MB | `adb shell` `/proc/<pid>/status` |

## 项目结构

```text
easyhmi/
├── Cargo.toml / Cargo.lock          # Rust workspace（5 crates）
├── crates/
│   ├── snake-core/                  # 贪吃蛇纯逻辑 + 10 单测
│   ├── snake-game/                  # NEON SNAKE（render/ui/main）
│   ├── angry-core/                  # 愤怒小鸟纯物理/关卡 + 10 单测
│   ├── angry-game/                  # ANGRY BIRDS（render/ui/main）
│   └── launcher/                    # 模拟 Android 桌面 + 内置小应用（render/ui/calc/calendar/main）
├── native/video-player/             # 独立视频播放器（FFmpeg 软解 + RGA + DRM）
├── examples/pump_rtu/              # 工业 RTU 泵控制器垂直切片工程
├── templates/pump_rtu/              # 可复制行业设备工程模板
├── projects/pump_demo/              # Studio 零起点创建/编辑演示工程
├── studio/                          # Studio MVP（Python stdlib 服务端 + 六工作区前端）
├── mcp/                             # easyhmi-mcp（Python stdlib MCP server + README）
├── agents/skills/easyhmi-game/      # AI 游戏开发 Skill + references + PROVENANCE
├── targets/rk3506/                  # device-capability.json、lv_conf.h、目标说明
├── schemas/                         # device-capability / game-scene-v1 / device-model / logic-model / scene / IR Schema
├── scenes/                          # angry_birds.json 场景 DSL 示例
├── scripts/                         # 环境/构建/部署/探针脚本
├── tests/hardware/                  # C 硬件探针（DRM + evdev）
├── docs/                            # 环境/硬件/游戏/视频播放/OpenGame 融合文档
├── docs/perf/                       # 启动器与视频播放性能原始数据 JSON
├── generated/screenshots/           # LVGL 快照 PNG
├── architecture-design-philosophy.md# 架构图设计哲学（Porcelain Strata）
├── easyhmi-architecture.png         # 1920×1280 技术架构图
├── LICENSING.md                     # 社区版/商业版授权与模块规划
├── THIRD_PARTY_NOTICES.md           # 第三方声明
├── LICENSE                          # Apache-2.0
└── README.md                        # 本文件
```

## 文档导航

- `docs/environment-setup.md` — 主机/交叉环境配置与验证
- `docs/hardware-validation.md` — RK3506 DRM/evdev 硬件验证记录
- `docs/neon-snake.md` — NEON SNAKE 设计与验证
- `docs/angry-birds.md` — ANGRY BIRDS 设计与验证
- `docs/opengame-fusion-step1.md` — OpenGame 融合第一步
- `docs/opengame-fusion-step2.md` — 融合第二步（模拟 Android 桌面 + MCP）
- `docs/launcher-performance.md` — RK3506 启动器性能负荷实测（CPU/内存/启动/频率/温度）
- `docs/video-playback.md` — RK3506 视频播放验证（720P 软解 + RGA + DRM、性能负荷与边界）
- `docs/stage2-simulation.md` — 阶段 2 确定性协议/IO 仿真、故障注入与录制回放
- `docs/studio-mvp.md` — Studio MVP 使用手册与零起点演示
- `mcp/README.md` — MCP 工具与宿主配置
- `targets/rk3506/device-capability.json` — 设备能力真值
- `scenes/angry_birds.json` — 场景 DSL 示例
- `agents/skills/easyhmi-game/SKILL.md` — EasyHMI 游戏开发 Skill

## 开源授权与商业版

本项目采用 **Open-Core + 双授权** 模式：

- **Community Edition（社区版）**：Apache-2.0，包含核心运行时、DRM/evdev 后端、示例游戏与面板、JSON DSL/Schema、基础编译/验证工具、`easyhmi-mcp` 14 个本地工具、`easyhmi-game` Skill。可免费用于个人和商业项目。
- **Pro / Enterprise（商业版）**：面向专业团队和 OEM 的独立授权模块，包括 UI Compiler Pro / 可视化编辑器 / 高级组件库、Modbus/RS485/CAN/OPC UA 等工业协议包、Cloud AI 与设备 Farm、Fleet & OTA、安全合规（SSO/RBAC/审计/安全启动）、私有化部署、SLA 与定制移植。
- **双授权选项**：需要闭源再分发核心或商业赔偿保障的客户可购买商业授权。

完整模块矩阵、收费方式、边界原则与落地建议见 **[`LICENSING.md`](LICENSING.md)**。第三方组件归属与许可证见 **[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md)**。

## 贡献指南

1. Fork 本项目并创建特性分支（如 `feat/my-game`）
2. 保持社区版模块仅依赖 Apache-2.0/MIT/OFL 等兼容许可依赖
3. 核心逻辑必须补充主机单元测试（`cargo test -p <core>`）
4. 新增场景/组件前先更新 Schema 与 `device-capability.json` 约束
5. 真机修改需通过 `run_ui_test` / `capture_screenshot` 并更新文档证据
6. 提交 Pull Request，描述验证方式与真机结果
7. 重大贡献按项目要求签署 DCO/CLA（用于未来商业双授权）

## 许可证

EasyHMI Community Edition 采用 [Apache License 2.0](LICENSE)。
商业版模块授权条款见 [LICENSING.md](LICENSING.md)。
