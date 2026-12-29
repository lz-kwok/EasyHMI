# NEON SNAKE（霓虹贪吃蛇）真机应用

基于 EasyHMI 架构与设计理念实现并部署到 RK3506 5 寸触摸屏（800x480）的贪吃蛇小游戏。

## 1. 特性

- **炫酷视觉**：霓虹网格背景、渐变光泽蛇身、带高光/眼睛的蛇头、脉冲发光能量食物、金属应急警示条纹障碍物、粒子爆炸/冲击波特效、暗角与扫描线氛围。
- **响应灵敏**：
  - 支持棋盘任意位置**滑动**（移动超过 26px 即刻触发方向，不等抬手）
  - 右侧 3×3 **虚拟方向键** + 中央暂停/继续键
  - 输入队列最多缓存 2 次转向，支持快速连续拐弯；禁止 180° 反向
  - 蛇移动带网格间平滑插值，30fps 渲染；触摸 indev 轮询周期 8ms
- **障碍物玩法**：
  - 开局随机生成 5 个障碍物，避免出生点附近和蛇前方走廊
  - 每吃 3 个食物升 1 级并新增障碍物（最多 18 个），速度同步加快
  - 撞墙、撞障碍物、撞到自己身体都会 Game Over
- **完整流程**：标题页 → 开始 → 暂停 → Game Over → 重新开始；最高分持久化到 `/root/.neon_snake_best`。

## 2. EasyHMI 架构映射

```text
crates/snake-core/          纯游戏逻辑（无 LVGL/硬件依赖，可单元测试）
        │  Game / Direction / Phase
        ▼
crates/snake-game/src/
  （逻辑层来自 snake-core）
  render.rs                   纯软件像素渲染（ARGB/XRGB8888 缓冲，可复用/可移植）
  ui.rs                       LVGL 9 界面层：棋盘 Canvas、侧边栏、D-pad、Overlay、触摸事件桥
  main.rs                     平台入口：LVGL Linux DRM + evdev、事件循环、状态/渲染调度
```

- **逻辑/渲染/平台解耦**：`snake-core` 不依赖 LVGL 和硬件；`render.rs` 只操作像素缓冲；`ui.rs` 只负责 LVGL 控件与输入；`main.rs` 负责 RK3506 的 DRM/evdev 平台接入。
- **复用成熟生态**：使用 `rs_lvgl 0.19.1` 自带的 vendored LVGL 9.6.1；显示直接使用 LVGL 内置 Linux DRM Dumb Buffer 后端，触摸使用内置 evdev 后端。
- **同源可移植**：渲染与逻辑不依赖目标硬件，后续可接 PC SDL2 仿真器或替换为 UI Compiler 生成代码。

## 3. RK3506 平台配置

- 显示设备：`/dev/dri/card0`（connector `DPI-1`，800x480@73.09Hz）
- 触摸设备：`/dev/input/event0`（Goodix Capacitive TouchScreen）
- LVGL 配置：`targets/rk3506/lv_conf.h`
  - `LV_COLOR_FORMAT_DEFAULT = LV_COLOR_FORMAT_XRGB8888`
  - `LV_USE_LINUX_DRM = 1`，`LV_LINUX_DRM_BACKEND = FBDEV`（Dumb Buffer）
  - `LV_USE_EVDEV = 1`
  - `LV_COLOR_DEPTH = 32`
- 交叉编译：`source scripts/env-rk3506.sh`（Buildroot GCC 12.4 + sysroot libdrm）
- `rs_lvgl_sys` 通过 `LVGL_CONFIG_PATH` 使用项目自定义 `lv_conf.h`（在 `.cargo/config.toml` 中配置）。

## 4. 构建、测试与部署

```bash
cd /home/leon/workspace/rk3506/easyhmi

# 纯逻辑单元测试（主机）
source scripts/env-host.sh
cargo test -p snake-core

# 构建 RK3506 发布版
./scripts/build-neon-snake.sh

# 通过 ADB 部署并启动（安装到 /usr/bin/neon-snake）
./scripts/deploy-neon-snake.sh
```

运行日志：`adb shell cat /tmp/neon-snake.log`

## 5. 操作说明

| 操作 | 功能 |
| --- | --- |
| 点击开始页/暂停页/结束页 | 开始、继续、重新开始 |
| 在棋盘上滑动（上/下/左/右） | 控制蛇移动方向 |
| 右侧方向键 | 控制方向 |
| 右侧中央键（暂停/播放图标） | 暂停/继续/重开（随状态变化） |
| 右侧底部 MENU 按钮 | 退出游戏并返回 EASYHMI ARCADE 启动面板 |

## 6. 真机验证记录（2026-12-29）

- 开发环境：Rust 1.101.0 + `rs_lvgl 0.19.1`（LVGL 9.6.1）+ Buildroot GCC 12.4
- 目标运行环境：RK3506G、Linux 6.1.118、Buildroot 2024.02、3 核 Cortex-A7、约 97MB 内存
- 真机确认（用户现场体验）：画面渲染与滑动/方向键操作均正常，障碍物、暂停、Game Over、重开流程正常
- `snake-core` 单元测试：**10 passed**
- Release 二进制：`/usr/bin/neon-snake`，约 1.3MB（stripped）
- 运行内存：VmRSS 约 **6.8MB**，VmSize 约 8.6MB（`/proc/<pid>/status`）
- 屏幕输出：via LVGL DRM Atomic KMS + Dumb Buffer，800x480

## 7. 已知注意事项

1. 本应用独占 `/dev/dri/card0` 的 DRM Master；同一时间只能运行一个显示应用（运行前需停止旧的 `neon-snake`/`snake-game` 或其它 DRM/compositor 程序）。
2. 应用退出时会调用 `lv_deinit()` 清理 DRM 资源；若被 `kill -9` 强制终止，重启应用即可重新获取 DRM Master。
3. 当前默认 800x480 为已实测的 5 寸屏分辨率；如更换屏幕需更新布局常量或目标配置。
