# OpenGame × EasyHMI 融合第二步落地记录

日期：2026-12-29  
目标：实现 `easyhmi-mcp`，将 EasyHMI 的构建、仿真、截图、硬件校验、ADB 部署能力开放给 Agent/MCP 宿主；同时把 NEON SNAKE 与 ANGRY BIRDS 集成到统一启动面板。

## 1. 统一启动面板（EASYHMI ARCADE）

新增 crate：`crates/launcher`（产物 `/usr/bin/easyhmi-launcher`）。

- 800x480 深色霓虹面板，标题 `EASYHMI ARCADE / SELECT A GAME TO LAUNCH`
- 两张可触摸游戏卡片：
  - **NEON SNAKE**（青色主题，软件绘制的霓虹蛇 + 能量食物预览，文案 `Swipe / D-Pad | Obstacles | High Score`）
  - **ANGRY BIRDS**（暖金主题，软件绘制的天空/弹弓/红鸟/木塔/绿猪预览，文案 `Drag Slingshot | Physics | 3 Levels`）
- 点击卡片后：释放 LVGL/DRM Master → 等待运行子进程游戏 → 游戏退出后重新初始化并回到面板
- 两个游戏都新增侧栏 **MENU** 按钮（44px 触控高度），点击退出回面板：
  - NEON SNAKE 重新排布侧栏以容纳 MENU（保留 D-pad、分数、最高分、速度）
  - ANGRY BIRDS 将 RESTART 与 MENU 并排放在侧栏底部
- 部署脚本：`scripts/deploy-easyhmi-panel.sh`（自动构建并部署面板 + 两个游戏，停止旧 DRM 应用并启动面板）
- 面板实测内存：VmRSS ≈ 5.1MB；截图验证见 `generated/screenshots/easyhmi-launcher.png`
- 真机用户确认：NEON SNAKE 与 ANGRY BIRDS 两个卡片点击进入正常，游戏内 MENU 均能返回面板，切换正常

> 注意：同一时刻只允许一个 DRM Master 应用运行；启动器通过“先 `lv_deinit` 释放 DRM，再运行子游戏，子游戏退出后重新初始化”的方式切换。

## 2. easyhmi-mcp 实现

文件：
- `mcp/easyhmi_mcp.py`：Python 标准库实现的 stdio JSON-RPC MCP 服务（兼容换行分隔 JSON 与 Content-Length framing）
- `mcp/easyhmi-mcp`：启动包装脚本
- `mcp/README.md`：使用说明与配置示例
- `opencode.json` + `~/.config/opencode/opencode.json`：已注册 MCP 服务 `easyhmi`，`opencode mcp list` 显示 `✓ easyhmi connected`

### 工具集（10 个）

| 工具 | 实现行为 |
| --- | --- |
| `get_device_capabilities` | 读取 `targets/rk3506/device-capability.json` 返回完整设备能力 |
| `list_components` | 列出 apps/cores/scenes/schemas/skills/LVGL 组件 |
| `validate_ui` | 校验 scene JSON：字段、viewport/playfield 边界、inset、physics、levels、blocks/pigs/material；返回 `valid/errors/warnings` |
| `inspect_ui` | 输出 scene 标题/风格/物理/关卡摘要/材质统计/控制方式 |
| `generate_ui` | 生成 `scenes/<id>.json` 场景模板并自动 validate |
| `build_ui` | 调用 `cargo build`（RK3506 ARMv7 release 自动 strip；host core 构建） |
| `run_simulator` | 运行 `snake-core` / `angry-core` 主机测试，解析 passed/failed |
| `capture_screenshot` | 通过 ADB 推送临时快照 binary，跑 LVGL snapshot，拉取 PPM 转 PNG 到 `generated/screenshots/`，默认恢复启动器面板 |
| `run_ui_test` | `core`（两 core 单测）/ `hardware`（ADB、DRM 800x480、Goodix event0、DRM 进程、日志）/ `all` |
| `deploy_device` | 调用白名单部署脚本（面板/贪吃蛇/愤怒小鸟），返回进程/日志/内存信息 |

### 已验证调用

- `initialize` / `tools/list`：返回 10 个工具
- `get_device_capabilities`：800x480 / 97MB / DRM+evdev
- `validate_ui(scenes/angry_birds.json)`：`valid: true`，无 warning
- `inspect_ui`：3 关摘要正确
- `run_simulator(angry-core)`：10 passed / 0 failed
- `list_components`：列出 3 个 app、1 个 scene、`easyhmi-game` skill
- `generate_ui`：生成并校验成功（测试用 scene 已清理）
- `build_ui(angry-core, host)`：成功
- `run_ui_test(hardware)`：DRM/触摸/进程/日志检查通过
- `capture_screenshot`：验证 launcher / neon-snake(play) / angry-birds(drag) 均成功生成 800x480 PNG，并自动恢复面板
- `deploy_device(easyhmi-launcher)`：通过 MCP 工具完成面板构建、ADB 推送、启动、进程/内存校验（VmRSS ≈ 5.1MB）

## 3. 下一步

1. 完成正式 EasyHMI UI DSL → Rust/LVGL 代码生成器，使 `generate_ui` 产出场景能直接编译为应用，而不只是脚手架。
2. 把 `capture_screenshot` 扩展为固定脚本化 UI 交互测试（点击/滑动/拖拽），对齐 OpenGame 的 playtest 流程。
3. 将 OpenGame Studio/MCP 作为外部 Agent 前端接入 easyhmi MCP，实现“自然语言需求 → 场景 DSL → 编译 → 截图 → 部署 RK3506”的完整 AI 闭环。
4. 补充 assets/media pipeline（2D 纹理、音效）与设备服务 Mock/Command 安全接口。
