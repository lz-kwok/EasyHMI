# EasyHMI

**AI-Native Embedded HMI Framework — 从对话到芯片的嵌入式界面开发框架**

[![License](https://img.shields.io/badge/License-Apache%202.0-green.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.101-orange.svg)](https://www.rust-lang.org/)
[![LVGL](https://img.shields.io/badge/LVGL-9.6.1-blue.svg)](https://lvgl.io/)
[![Target](https://img.shields.io/badge/Target-RK3506%20%7C%20ARMv7-red.svg)](#硬件平台)
[![MCP](https://img.shields.io/badge/MCP-easyhmi--mcp-purple.svg)](mcp/README.md)
[![Hardware](https://img.shields.io/badge/Verified-RK3506%205--inch%20DRM%2Fevdev-brightgreen.svg)](docs/hardware-validation.md)

EasyHMI 是一个面向嵌入式设备的 AI-Native HMI 开发框架：首期目标平台为 **RK3506 + Linux + LVGL 9.6 + Rust**。它把设备能力描述、声明式场景 DSL、纯逻辑/确定性仿真、LVGL 原生运行时、PC 仿真、真机 DRM/evdev 部署、截图验证和 MCP/Agent 工具串成一条可工作的端到端链路。

当前仓库已包含一个可直接开机显示的 **EASYHMI ARCADE** 统一游戏面板，以及两个真机验证通过的小游戏：**NEON SNAKE**（霓虹贪吃蛇）和 **ANGRY BIRDS: SLINGSHOT STRIKE**（愤怒的小鸟），并通过 `easyhmi-mcp` 向 OpenCode / OpenGame 等 MCP 宿主开放 10 个开发和设备工具。

![EasyHMI 技术架构图](easyhmi-architecture.png)

> 浅色架构图设计哲学见 `architecture-design-philosophy.md`（Porcelain Strata）。

## 项目简介

- **平台**：Rockchip RK3506G（3× Cortex-A7，ARMv7 hardfloat，97MB RAM，无 GPU/浏览器）
- **显示/输入**：DRM/KMS（Dumb Buffer + Atomic KMS，800×480 @ 73.09Hz）+ evdev Goodix 触摸屏
- **界面栈**：LVGL 9.6.1（`rs_lvgl 0.19.1` vendored）+ 自研软件像素渲染器
- **语言与构建**：Rust 1.101（`armv7-unknown-linux-gnueabihf`）+ Buildroot GCC 12.4 sysroot
- **AI 接口**：`easyhmi-mcp`（stdio JSON-RPC，10 个工具）+ `easyhmi-game` Agent Skill
- **开箱即用**：`/etc/init.d/S99easyhmi-launcher` 开机自启游戏面板；原厂 `rk_demo` LVGL Demo 已注释禁用

## 功能特性

- ✅ **统一游戏启动面板 EASYHMI ARCADE**：两张触摸卡片（NEON SNAKE / ANGRY BIRDS）软件绘制预览；选中后释放 DRM Master 运行游戏，游戏内 MENU 退出后自动回到面板
- ✅ **NEON SNAKE 霓虹贪吃蛇**：滑动/方向键控制、随机障碍物、脉冲能量食物、粒子/冲击波、暂停/重开、最高分持久化
- ✅ **ANGRY BIRDS 愤怒的小鸟**：3 关（木/冰/石结构）、拖拽弹弓 + 实时弹道预览、120Hz 固定步长物理、可破坏方块/绿猪、木屑/冰晶/石屑/粒子与冲击波、RESTART/MENU、关卡推进与失败重试
- ✅ **确定性纯逻辑核心**：`snake-core` / `angry-core` 无 LVGL/硬件依赖，主机单元测试各 10 个，共 20 个通过
- ✅ **DRM/KMS + evdev 真机链路**：LVGL 内置 Linux DRM FBDEV（Dumb Buffer）与 evdev 后端，800×480 验证通过；运行内存 VmRSS 约 4.9–7.2MB
- ✅ **声明式契约**：`device-capability.json`、`game-scene-v1` JSON DSL、JSON Schema 与 `validate_ui` / `inspect_ui` / `generate_ui`
- ✅ **easyhmi-mcp 工具链**：设备能力、组件列表、场景校验/检查/生成、交叉构建、确定性仿真、ADB 快照、硬件测试、一键部署
- ✅ **Agent Skill**：`easyhmi-game`（参考 OpenGame 工作流，包含 brief / 3C / Game Feel / 风格 / 验证门禁 / RK3506 目标说明）
- ✅ **硬件验证**：DRM connector `DPI-1` 800×480@73.09Hz、Dumb Buffer/Page Flip 3286 帧 @73fps、Goodix 触摸 17 次按下/200 条事件
- ✅ **开机自启**：项目面板替代原厂 LVGL demo 自动启动；已通过真机重启验证

## 技术架构

EasyHMI 分为 5 层，详见架构图 `easyhmi-architecture.png`：

```text
┌────────────────────────────────────────────────────────────┐
│ 01 AGENT INTERFACE                                         │
│    OpenCode / OpenGame / MCP Hosts → easyhmi-mcp (10 tools)│
│    Agent Skill: easyhmi-game                               │
├────────────────────────────────────────────────────────────┤
│ 02 DECLARATIVE CONTRACTS                                   │
│    device-capability.json · game-scene-v1.json · schemas/  │
├────────────────────────────────────────────────────────────┤
│ 03 RUST WORKSPACE                                          │
│    Pure Logic Cores → Software Renderers → LVGL 9.6 UI     │
│    → Apps / Launcher (easyhmi-launcher / 2 games)          │
├────────────────────────────────────────────────────────────┤
│ 04 PLATFORM BRIDGE                                        │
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
└── launcher/         EASYHMI ARCADE 面板：预览渲染 + 卡片 + 子进程切换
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
| Schema | JSON Schema Draft 2020-12（`device-capability` / `game-scene-v1`） |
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

> 注意：同一时刻只允许一个 DRM Master 应用运行；启动器会先释放 DRM 再运行游戏，游戏 MENU 退出后重新获得 DRM 回到面板。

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

# 4) 一键部署统一面板 + 两个游戏（停止旧 DRM 应用并启动面板）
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
| `scripts/deploy-easyhmi-panel.sh` | 部署面板 + 两个游戏到 `/usr/bin` 并启动 |
| `scripts/run-hw-probe.sh` | 运行 C 硬件探针（DRM Dumb Buffer/Modeset/PageFlip + evdev 触摸） |

## 应用与游戏

### EASYHMI ARCADE（统一面板）

- 可执行文件：`/usr/bin/easyhmi-launcher`
- 两张可触摸卡片：**NEON SNAKE**（青色）、**ANGRY BIRDS**（暖金）
- 点击卡片启动对应游戏；游戏内右侧 **MENU** 按钮退出并返回面板
- 内存：VmRSS ≈ 4.9–5.1MB

![EASYHMI ARCADE 启动面板](generated/screenshots/easyhmi-launcher.png)

### NEON SNAKE（霓虹贪吃蛇）

- 可执行文件：`/usr/bin/neon-snake`；源码：`crates/snake-core` + `crates/snake-game`
- 操作：棋盘滑动 / 右侧 D-pad 转向；中央键暂停/继续/重开；**MENU** 返回面板
- 玩法：随机障碍物、脉冲能量食物、碰撞 Game Over、最高分保存 `/root/.neon_snake_best`
- 详情：`docs/neon-snake.md`

![NEON SNAKE 真机游戏画面](generated/screenshots/neon-snake-play.png)

### ANGRY BIRDS: SLINGSHOT STRIKE（愤怒的小鸟）

- 可执行文件：`/usr/bin/angry-birds`；源码：`crates/angry-core` + `crates/angry-game`
- 3 关：Woodland Outpost → Ice Fortress → Stone Citadel
- 操作：按住红鸟向后拖拽瞄准（实时轨迹点），松手发射；**RESTART** 重开；**MENU** 返回面板
- 物理：固定 120Hz，重力 900 px/s²，最大拖拽 64px，发射系数 9.2；木/冰/石可破坏；绿猪目标
- 详情：`docs/angry-birds.md`

![ANGRY BIRDS 拖拽瞄准画面](generated/screenshots/angry-birds-drag.png)

## MCP 工具（easyhmi-mcp）

实现：`mcp/easyhmi_mcp.py`（仅 Python 标准库），启动包装：`mcp/easyhmi-mcp`。已注册到 OpenCode 全局和项目配置（`opencode.json`、`~/.config/opencode/opencode.json`）。

| 工具 | 功能 |
| --- | --- |
| `get_device_capabilities` | 返回 RK3506 设备能力（显示/触摸/内存/工具链/部署约束） |
| `list_components` | 列出 apps/cores/scenes/schemas/skills/LVGL 组件 |
| `validate_ui` | 校验 scene JSON（字段/布局/物理/关卡/材质/设备分辨率） |
| `inspect_ui` | 输出 scene 结构、风格、物理、关卡、实体摘要 |
| `generate_ui` | 生成 `scenes/<id>.json` 模板并自动校验 |
| `build_ui` | 构建游戏/面板（RK3506 release 自动 strip）或 host core |
| `run_simulator` | 运行 `snake-core`/`angry-core` 确定性测试，返回 passed/failed |
| `capture_screenshot` | ADB 运行 LVGL 快照并转 PNG 到 `generated/screenshots/`，默认恢复面板 |
| `run_ui_test` | `core` / `hardware` / `all` 验证套件（ADB、DRM、触摸、进程、日志） |
| `deploy_device` | 调用白名单部署脚本推送并启动应用，检查进程/日志/内存 |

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
- **第二步（已完成）**：实现 `easyhmi-mcp` 10 个工具并注册 OpenCode；统一面板接入，详见 `docs/opengame-fusion-step2.md`
- **后续**：正式 UI DSL → Rust/LVGL 代码生成器、脚本化交互 playtest、OpenGame Studio 调用 EasyHMI MCP 的端到端 AI 闭环

> OpenGame 借鉴仅限工作流/技能概念和验证门禁，不包含其浏览器运行时或模板源码；归属见 `agents/skills/easyhmi-game/PROVENANCE.md`。

## 开机自启动配置

板端已配置开机自动启动 EASYHMI ARCADE 面板，并禁用原厂 LVGL demo：

- 新增 `/etc/init.d/S99easyhmi-launcher`：启动 `/usr/bin/easyhmi-launcher`，日志 `/tmp/easyhmi-launcher.log`
- 原 `/etc/init.d/pre_init/S10lv_demo`：`rk_demo &` 与 `sleep 1` 已注释
- 原始脚本备份：`/root/S10lv_demo.original`

```bash
# 管理自启动服务
adb shell /etc/init.d/S99easyhmi-launcher stop
adb shell /etc/init.d/S99easyhmi-launcher start
adb shell /etc/init.d/S99easyhmi-launcher restart
```

重启验证结果：`rk_demo` 未启动，`/usr/bin/easyhmi-launcher` 自动运行，DRM 800×480 `connected/enabled`，日志输出 `EASYHMI LAUNCHER panel ready`。

## 验证与证据

| 验证项 | 结果 | 记录 |
| --- | --- | --- |
| `snake-core` 单测 | 10 passed | `docs/neon-snake.md` |
| `angry-core` 单测 | 10 passed | `docs/angry-birds.md` |
| DRM Modeset/Dumb Buffer/PageFlip | 3286 帧 / 45s ≈ 73.0fps | `docs/hardware-validation.md` |
| Goodix evdev 触摸 | 17 次按下 / 200 条事件，0..799 / 0..479 | `docs/hardware-validation.md` |
| 面板/游戏真机体验 | 两个游戏切换与 MENU 返回正常 | `docs/opengame-fusion-step2.md` |
| LVGL 快照 | `generated/screenshots/*.png` | `easyhmi-launcher` / `neon-snake-play` / `angry-birds-drag` |
| 运行内存 | 面板 4.9–5.1MB；游戏约 6.7–7.5MB | `adb shell` `/proc/<pid>/status` |

## 项目结构

```text
easyhmi/
├── Cargo.toml / Cargo.lock          # Rust workspace（5 crates）
├── crates/
│   ├── snake-core/                  # 贪吃蛇纯逻辑 + 10 单测
│   ├── snake-game/                  # NEON SNAKE（render/ui/main）
│   ├── angry-core/                  # 愤怒小鸟纯物理/关卡 + 10 单测
│   ├── angry-game/                  # ANGRY BIRDS（render/ui/main）
│   └── launcher/                    # EASYHMI ARCADE 面板
├── mcp/                             # easyhmi-mcp（Python stdlib MCP server + README）
├── agents/skills/easyhmi-game/      # AI 游戏开发 Skill + references + PROVENANCE
├── targets/rk3506/                  # device-capability.json、lv_conf.h、目标说明
├── schemas/                         # device-capability / game-scene-v1 JSON Schema
├── scenes/                          # angry_birds.json 场景 DSL 示例
├── scripts/                         # 环境/构建/部署/探针脚本
├── tests/hardware/                  # C 硬件探针（DRM + evdev）
├── docs/                            # 环境/硬件/游戏/OpenGame 融合文档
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
- `docs/opengame-fusion-step2.md` — 融合第二步（面板 + MCP）
- `mcp/README.md` — MCP 工具与宿主配置
- `targets/rk3506/device-capability.json` — 设备能力真值
- `scenes/angry_birds.json` — 场景 DSL 示例
- `agents/skills/easyhmi-game/SKILL.md` — EasyHMI 游戏开发 Skill

## 开源授权与商业版

本项目采用 **Open-Core + 双授权** 模式：

- **Community Edition（社区版）**：Apache-2.0，包含核心运行时、DRM/evdev 后端、示例游戏与面板、JSON DSL/Schema、基础编译/验证工具、`easyhmi-mcp` 10 个本地工具、`easyhmi-game` Skill。可免费用于个人和商业项目。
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
