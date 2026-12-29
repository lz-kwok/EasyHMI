# OpenGame × EasyHMI 融合第二步落地记录

日期：2026-12-29  
目标：实现 `easyhmi-mcp`，将 EasyHMI 的构建、仿真、截图、硬件校验、ADB 部署能力开放给 Agent/MCP 宿主；同时把 NEON SNAKE 与 ANGRY BIRDS 集成到模拟 Android 桌面启动器。

## 1. 模拟 Android 桌面启动器（easyhmi-launcher）

新增 crate：`crates/launcher`（产物 `/usr/bin/easyhmi-launcher`）。

- 800x480 双页模拟 Android 桌面：Material You 风格流体壁纸（黄昏蓝紫渐变 + 光斑 + 流带 + 星点），顶部状态栏（`9:41`、通知点、信号条、Wi-Fi、电池）；第 1 页为搜索栏 “Search apps, games & more” + 天气组件 + 15 个应用图标网格，第 2 页为 “Tools & widgets” + 日历议程/天气小组件 + 7 个工具应用；两页共享页面指示点（2 个）、半透明 Dock 与三键导航栏（返回/主页/多任务）
- 软件画布（`render.rs`，XRGB8888 800×480）负责壁纸、状态图标、全部应用图标与 Dock/Nav 栏；LVGL 文本层负责时间、搜索提示、天气文案与应用名称（带柔和深色描边保证可读性）
- 15 个应用网格图标（5 列 × 3 行，60px）：
  - 标准应用风格模拟：Clock（表盘）、Calendar（日历页 29）、Weather（太阳云）、Calculator（深色计算器 + LED 数字）、Music（粉红音符）、Settings（齿轮）、Files（蓝色文件夹）、Maps（地图 + 红色图钉）、Play Store（彩色三角）、Email（蓝底信封）、Notes（黄色便签）、Recorder（红色麦克风）、Contacts（蓝底联系人头像）
  - 游戏入口（第三行右侧）：**NEON SNAKE**（霓虹网格 + 发光绿蛇 + 能量点）、**ANGRY BIRDS**（天空/草地 + 弹弓 + 红鸟 + 绿猪）
- Dock 5 图标（56px）：Phone（绿色听筒）、Messages（蓝色气泡）、Chrome（红黄绿圆环 + 蓝心）、Camera（深色机身 + 镜头）、Gallery（四色风车）
- 第 2 页新增 7 个工具图标：Browser（地球）、Wallet（钱包）、Translate（A/文字气泡）、**Video**（视频播放器入口）、Radio（收音机）、Compass（指南针）、Fitness（爱心），以及日历议程/天气两个可点击小组件
- 屏幕滑动切换：全屏透明触摸层统一处理 PRESSED / PRESSING / RELEASED；桌面水平拖动时两页画布随手指移动（首尾页 1/3 阻尼），松手按 92px 阈值翻页并以 190ms ease-out 动画吸附；滑动过程不触发点击
- 内置小应用（进入后隐藏桌面容器、显示 app 画布与 LVGL 标签层；点击应用栏返回或底部导航返回桌面并恢复进入前的页面）：
  - Calendar：月视图（`calendar.rs` 计算闰年/月天数/星期，Sakamoto 算法），前后翻月、点选日期、今日 29 日高亮
  - Calculator：`calc.rs` 四则运算状态机（连续运算、小数、百分号、正负号、退格、除零 Error），深色 Material 键位
  - Clock（表盘 + 世界时钟）、Weather（主卡 + 逐小时 + 5 日）、Notes（双栏便签选择）、Music（播放/暂停切换）、Settings（4 个开关）、Recorder（开始/停止 + 实时计时）、Files、Maps
  - 其他标准应用（Play Store、Email、Contacts、Phone、Messages、Chrome、Camera、Gallery、Browser、Wallet、Translate、Radio、Compass、Fitness）进入统一模拟应用页
- 游戏入口：点击第 1 页 **NEON SNAKE** / **ANGRY BIRDS** 图标后释放 LVGL/DRM Master → 等待运行子进程游戏 → 子进程退出后重新初始化并恢复进入前的桌面页
- 视频入口：点击第 2 页 **Video** 图标先进入启动器内视频文件列表；点击文件后释放 LVGL/DRM Master 并以文件路径运行 `/usr/bin/easyhmi-video <path>`；EOF/退出后重新初始化并回到文件列表（列表返回键回第 2 页桌面）
- 独立视频播放器 `/usr/bin/easyhmi-video`：TF 卡 720P H.264/MJPEG 软解 + RGA 缩放 + DRM 双缓冲；桌面 Video 图标先显示文件列表（名称/路径/大小），点击文件后带路径启动，播放结束返回列表；详见证 `docs/video-playback.md`
- 两个游戏都保留侧栏 **MENU** 按钮（44px 触控高度），点击退出回桌面：
  - NEON SNAKE 重新排布侧栏以容纳 MENU（保留 D-pad、分数、最高分、速度）
  - ANGRY BIRDS 将 RESTART 与 MENU 并排放在侧栏底部
- 部署脚本：`scripts/deploy-easyhmi-panel.sh`（自动构建并部署桌面启动器 + 两个游戏，停止旧 DRM 应用并启动桌面）
- 桌面实测内存：性能采样版本 VmRSS 9,176–9,344 KiB；加入 Video 入口与页面恢复后约 9,372–9,480 KiB（约 9.2–9.3 MiB）；截图见 `generated/screenshots/easyhmi-launcher.png`、`easyhmi-home-tools.png`、`easyhmi-calendar.png`、`easyhmi-calculator.png`
- 性能负荷实测（CPU/内存/启动/频率/温度）见 `docs/launcher-performance.md` 与原始数据 `docs/perf/rk3506-launcher-perf.json`
- 真机验证（ADB 注入 `/dev/input/event0` 触摸序列）：左滑 (700,220)→(100,220) 后页面切到第 2 页，此时点击 (552,284) 不再启动游戏（进入 Radio 模拟应用）；点击底部 Home (400,461) 回首页、右滑回第 1 页后点击 NEON SNAKE (552,284) → 启动 `/usr/bin/neon-snake`，点击游戏 MENU (716,410) → 返回桌面；日志与进程切换均正常
- 快照脚本验证（`EASYHMI_VIEW` + `EASYHMI_QA_TAPS` 回放点击）：左右滑动切页、Calendar 翻月到 2027-01 并选中 15 日、Calculator 输入 `12 + 30 =` 得到 `42`、Notes 切换、Music 播放、Settings 开关、Recorder 计时 00:02、第 2 页小组件进入 Calendar、模拟应用页返回第 2 页均通过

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
| `capture_screenshot` | 通过 ADB 推送临时快照 binary，跑 LVGL snapshot，拉取 PPM 转 PNG 到 `generated/screenshots/`，默认恢复桌面启动器；启动器支持 `view` 跳转页面/小应用与 `qa_taps` 回放点击/滑动 |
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
- `capture_screenshot`：验证 launcher / neon-snake(play) / angry-birds(drag) 均成功生成 800x480 PNG，并自动恢复桌面
- `deploy_device(easyhmi-launcher)`：通过 MCP 工具完成桌面构建、ADB 推送、启动、进程/内存校验（VmRSS ≈ 6.2MB）

## 3. 下一步

1. 完成正式 EasyHMI UI DSL → Rust/LVGL 代码生成器，使 `generate_ui` 产出场景能直接编译为应用，而不只是脚手架。
2. 将 `capture_screenshot` 的 `qa_taps` 回放扩展为可断言结果的固定 UI 交互测试（点击/滑动/拖拽），对齐 OpenGame 的 playtest 流程。
3. 将 OpenGame Studio/MCP 作为外部 Agent 前端接入 easyhmi MCP，实现“自然语言需求 → 场景 DSL → 编译 → 截图 → 部署 RK3506”的完整 AI 闭环。
4. 补充 assets/media pipeline（2D 纹理、音效）与设备服务 Mock/Command 安全接口。
