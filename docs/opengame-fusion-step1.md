# OpenGame × EasyHMI 融合第一步落地记录

日期：2026-12-29  
目标：按 OpenGame 风格先建立 EasyHMI 的 AI 游戏开发基础（Skill / 设备能力 / 场景 DSL / 示例），并用其设计、实现、部署一个 RK3506 真机游戏《ANGRY BIRDS: SLINGSHOT STRIKE》。

## 1. 第一步交付物

| 交付物 | 路径 | 对应 OpenGame 概念 |
| --- | --- | --- |
| EasyHMI 游戏 Skill | `agents/skills/easyhmi-game/SKILL.md` | `skills/openmotion-game/SKILL.md` 工作流与质量门禁 |
| 游戏简报模板 | `agents/skills/easyhmi-game/references/game-brief.md` | game brief / 验收清单 |
| 3C 与触屏控制指南 | `agents/skills/easyhmi-game/references/game-3c.md` | 3C modules / 控制与手感 |
| Game Feel 指南 | `agents/skills/easyhmi-game/references/game-feel.md` | game feel & craft |
| 风格统一指南 | `agents/skills/easyhmi-game/references/game-stylization.md` | stylization / art cohesion |
| 验证门禁 | `agents/skills/easyhmi-game/references/verification-gates.md` | validate/simulate/playtest/capture/publish gates |
| RK3506 目标说明 | `agents/skills/easyhmi-game/references/rk3506-target.md` | 目标平台约束 |
| 开源归属说明 | `agents/skills/easyhmi-game/PROVENANCE.md` | Apache-2.0 归属 |
| 设备能力描述 | `targets/rk3506/device-capability.json` | 设备能力/约束（对应 EasyHMI device capability） |
| 设备能力 Schema | `schemas/device-capability.schema.json` | JSON Schema 校验 |
| 场景 DSL 示例 | `scenes/angry_birds.json` | 游戏描述/关卡/物理/风格（对应 EasyHMI JSON DSL） |
| 场景 DSL Schema | `schemas/game-scene-v1.schema.json` | Schema 校验 |
| 游戏示例实现 | `crates/angry-core` + `crates/angry-game` | OpenGame 模板/游戏项目（改写为 Rust/LVGL9 原生） |
| 游戏文档 | `docs/angry-birds.md` | 运行/验证/使用说明 |

## 2. 与 OpenGame 的映射关系

- **保留其“超级游戏 Agent”工作流**：设备能力 → 简报/场景 → 确定性逻辑 → 视觉/触控实现 → 验证门禁 → 真机部署。
- **保留其质量理念**：统一插画风格、英雄高对比度、首秒清晰引导、3C/手感、命中反馈、状态完整（Intro/Aiming/Flying/Clear/Failed/Restart）。
- **改写为嵌入式实现**：不引入 Node/React/Chromium/Three.js/Cocos；使用 EasyHMI 既有 Rust 1.101 + LVGL 9.6.1（Dumb Buffer DRM + evdev）+ 软件像素渲染。
- **确定性逻辑移植**：`angry-core` 类似 OpenGame 的 `logic.js` 契约，但用 Rust 实现并对 AABB/圆形物理、碰撞、得分、过关/失败/重试做主机单元测试（10 个测试）。
- **不引入运行时 JSON 解析**：`scenes/angry_birds.json` 作为设计/校验输入，设备端运行编译期嵌入的 Rust 关卡数据。

## 3. 第一个样例：ANGRY BIRDS: SLINGSHOT STRIKE

- 3 关：Woodland Outpost / Ice Fortress / Stone Citadel
- 物理：固定 120Hz，重力 900 px/s²，弹弓最大拖拽 64px，发射系数 9.2
- 实体：红鸟、绿猪、木/冰/石可破坏方块；木屑/冰晶/石屑/绿猪爆炸粒子与冲击波
- 交互：触屏拖拽瞄准（实时轨迹点）→ 松开发射；RESTART 随时重开；点击遮罩开始/下一关/重试
- 布局：800x480；棋盘面板 620x428 + 画布 600x408 内缩 10px；侧栏 144x428；无边缘裁切
- 真机：`/usr/bin/angry-birds`，约 1.5MB stripped（含调试快照模式），运行 VmRSS ≈ 7.2MB
- 验证：`cargo test -p angry-core` 10 passed；LVGL 快照验证 Intro/Aiming/Flying 画面；用户现场确认画面和操作正常

## 4. 下一步（融合第二步）

1. 实现 `easyhmi-mcp`，把现有 `check-env.sh` / core test / cross build / snapshot / `deploy-*.sh` 包装为 MCP 工具：
   - `get_device_capabilities`、`list_components`、`validate_ui`、`inspect_ui`、`generate_ui`
   - `build_ui`、`run_simulator`、`capture_screenshot`、`run_ui_test`、`deploy_device`
2. 为 EasyHMI 定义正式 JSON DSL/Compiler，使 `scenes/angry_birds.json` 可生成 Rust 常量/代码，而不是手工镜像。
3. 接 OpenGame 的 Agent Skill / MCP 作为外部前端，让 OpenGame 生成场景/素材后调用 EasyHMI MCP 完成 RK3506 真机构建、部署与试玩闭环。
