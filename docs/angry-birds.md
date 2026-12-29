# ANGRY BIRDS: SLINGSHOT STRIKE（RK3506 真机游戏）

参考 OpenGame 的游戏设计/风格与验证理念，在 EasyHMI 上实现的触屏弹射物理小游戏。

## 1. 游戏内容

- **标题**：ANGRY BIRDS: SLINGSHOT STRIKE
- **类型**：2D 弹射物理 + 破坏解谜
- **核心目标**：拖拽弹弓上的红鸟，松手弹射摧毁木/冰/石结构与绿猪，消灭所有猪过关。
- **关卡（3 关）**：
  1. `LEVEL 1 - WOODLAND OUTPOST`：木塔 + 3 只猪，3 只鸟
  2. `LEVEL 2 - ICE FORTRESS`：冰柱木梁双层堡垒 + 3 只猪，4 只鸟
  3. `LEVEL 3 - STONE CITADEL`：石堡高塔 + 4 只猪，4 只鸟
- **计分**：
  - 破坏木块 +500 / 冰块 +800 / 石块 +1000
  - 消灭绿猪 +5000
  - 过关剩余每只鸟 +1000
- **状态流程**：Intro（关卡介绍/开始）→ Aiming（拖拽瞄准）→ Flying（发射物理）→ LevelClear（过关/下一关）→ LevelFailed（失败/重试）；`RESTART` 可随时重开当前关卡。

## 2. 操作方式

| 操作 | 功能 |
| --- | --- |
| 点击 Intro/Clear/Fail 遮罩 | 开始 / 下一关 / 重试 |
| 按住红鸟并向后拖拽 | 调整弹弓拉力和角度，显示预测轨迹点 |
| 松开手指 | 发射红鸟（速度 = 反方向 × 拉力 × 9.2） |
| 右侧 `RESTART` 按钮 | 重开当前关卡（保留之前关卡累计分数） |
| 右侧 `MENU` 按钮 | 退出游戏并返回 EASYHMI ARCADE 启动面板 |

- 拖拽命中区半径约 95px，适合 5 寸触摸屏。
- 拖拽最大半径 64px，轨迹预览 16 个弹道点。
- 小拖拽（<10px）会取消并让红鸟回弹，不消耗鸟。

## 3. 视觉与手感设计

- **风格公式**：vivid illustrated backyard siege（暖色黄昏天空、远山、草地与泥土剖面、红鸟英雄、木/冰/石材质区分、绿色猪目标）。
- **角色**：红鸟有眼睛/眉毛/喙/羽冠/尾巴/高光；猪有耳朵、猪鼻、眼睛、愤怒眉毛和受伤裂纹/红闪。
- **结构**：木块木纹+钉子，冰块高光裂纹，石块斑点倒角；受损后显示裂纹与受击白闪。
- **反馈**：拖拽轨迹点、飞行拖尾、木屑/冰晶/石屑/绿猪粒子爆炸、冲击波环、绿猪击杀全屏暖闪。
- **稳定物理**：固定 120Hz 步进，质量/弹性/摩擦/位置修正，初始塔结构可稳定站立；静态结构通过单元测试验证。

## 4. EasyHMI 架构映射

```text
crates/angry-core/           纯逻辑/物理（无 LVGL/硬件依赖，10 个单测）
  ├─ 3 个关卡数据、材质/血量/分数
  ├─ 弹弓拖拽/发射/弹道预测
  ├─ AABB 方块 + 圆形猪/鸟物理碰撞、破坏与事件
  └─ 关卡状态机（Intro/Aiming/Flying/Clear/Failed）
        │
crates/angry-game/src/
  ├─ render.rs               软件像素渲染 600x408 XRGB8888（天空/云/山/草地/弹弓/角色/方块/粒子）
  ├─ ui.rs                   LVGL 9.6 UI：棋盘 Canvas、侧栏 HUD、RESTART、Overlay、触摸事件桥
  └─ main.rs                 DRM/evdev 平台入口、事件循环、30fps 渲染、特效调度
```

- 共享 LVGL 配置：`targets/rk3506/lv_conf.h`（由 `.cargo/config.toml` 的 `LVGL_CONFIG_PATH` 指向）
- 设备能力描述：`targets/rk3506/device-capability.json`
- 场景 DSL：`scenes/angry_birds.json`（设计/验证产物，设备端运行 AOT Rust 常量，不解析 JSON）
- 布局：棋盘面板 620x428（画布 600x408 四周各 10px 内缩），侧栏 144x428，整体 800x480 居中。

## 5. 构建、测试与部署

```bash
cd /home/leon/workspace/rk3506/easyhmi

# 纯逻辑/物理测试
source scripts/env-host.sh
cargo test -p angry-core        # 10 passed

# 构建 RK3506 release（自动 strip）
./scripts/build-angry-birds.sh

# 通过 ADB 部署并启动（自动停止旧 DRM 应用）
./scripts/deploy-angry-birds.sh
```

- 安装路径：`/usr/bin/angry-birds`
- 运行日志：`adb shell cat /tmp/angry-birds.log`
- 统一入口：`./scripts/deploy-easyhmi-panel.sh` 启动 EASYHMI ARCADE 面板，从卡片进入游戏，MENU 返回面板
- 停止：`adb shell 'kill $(pidof angry-birds)'`

## 6. 验证记录（2026-12-29）

- `cargo test -p angry-core`：**10 passed**（关卡加载、初始结构稳定性、拖拽上限/发射方向、小拖拽取消、直击毁猪过关、击碎木块、弹道预测、关卡推进/失败重试、最后一关循环、弹道可达性）
- 释放版本：ARM 32-bit EABI5 stripped，约 **1.5MB**
- 板端运行环境：RK3506G / Linux 6.1.118 / Buildroot 2024.02 / 800x480 5 寸屏 / Goodix evdev
- 启动日志：`ANGRY BIRDS started (800x480 DRM/evdev)`，无报错
- 运行内存：`VmRSS ≈ 7.2MB`，`VmSize ≈ 8.6MB`
- LVGL 快照验证：Intro 遮罩、拖拽瞄准（轨迹点）、飞行画面、首关 3 只猪/木塔完整在边框内，无裁切/溢出；云、山、草地、角色、HUD 渲染正常
- 用户真机体验确认：**画面和操作都正常**（拖拽瞄准、发射、破坏反馈、按钮/关卡流程正常）

## 7. 调试/截图模式（用于 AI 自动化验证）

应用支持隐藏调试环境变量（不影响正常启动）：

```bash
# 截取 Intro 截图
adb shell 'NEON_BIRDS_SNAPSHOT=/tmp/shot.ppm /tmp/angry-birds'

# 截取拖拽瞄准状态截图
adb shell 'NEON_BIRDS_STATE=drag NEON_BIRDS_SNAPSHOT=/tmp/drag.ppm /tmp/angry-birds'

# 截取飞行/碰撞状态截图
adb shell 'NEON_BIRDS_STATE=flying NEON_BIRDS_SNAPSHOT=/tmp/fly.ppm /tmp/angry-birds'
```

快照输出为 800x480 RGB888 PPM，可拉取到主机转换 PNG 检查。注意截图模式会短暂占用 DRM Master，运行前需先停止正在运行的游戏进程。
