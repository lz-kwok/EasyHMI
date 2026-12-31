# EasyHMI MCP Server（融合第二步）

`easyhmi-mcp` 是 EasyHMI 的 stdio MCP 服务，把 RK3506 设备能力、场景 DSL 校验、Rust/LVGL 构建、确定性仿真、ADB 截图、硬件检查和部署包装成 Agent 可调用工具，供 OpenGame / OpenCode / Claude Code / Codex 等 MCP 宿主使用。

## 1. 启动方式

```bash
# 直接启动（stdio JSON-RPC）
/home/leon/workspace/rk3506/easyhmi/mcp/easyhmi-mcp
```

已注册到 OpenCode：
- 项目配置：`easyhmi/opencode.json`
- 全局配置：`~/.config/opencode/opencode.json`

OpenCode 中可用 `opencode mcp list` 查看状态（应显示 `✓ easyhmi connected`）。
在其他 MCP 宿主的配置中可参考：

```json
{
  "mcp": {
    "servers": {
      "easyhmi": {
        "type": "local",
        "command": [
          "/usr/bin/python3",
          "/home/leon/workspace/rk3506/easyhmi/mcp/easyhmi_mcp.py"
        ]
      }
    }
  }
}
```

或通用 MCP stdio 配置：

```json
{
  "mcpServers": {
    "easyhmi": {
      "command": "/usr/bin/python3",
      "args": [
        "/home/leon/workspace/rk3506/easyhmi/mcp/easyhmi_mcp.py"
      ]
    }
  }
}
```

## 2. 工具清单（14 个）

| 工具 | 作用 |
| --- | --- |
| `get_device_capabilities` | 返回 RK3506 5 寸屏设备能力（800x480 DRM、Goodix evdev、内存/CPU、约束、部署方式） |
| `list_components` | 列出 EasyHMI 应用、纯逻辑 core、场景、Schema、Skill、LVGL 组件 |
| `validate_ui` | 校验 `scenes/*.json`：JSON 解析、必需字段、viewport/playfield、物理参数、关卡/方块/猪合法性、设备分辨率约束 |
| `inspect_ui` | 输出场景摘要：标题、风格、viewport、物理、关卡、实体数量、材质分布、控制方式 |
| `generate_ui` | 根据 id/title/brief 生成 `scenes/<id>.json` 场景模板并自动校验 |
| `build_ui` | 构建 `neon-snake` / `angry-birds` / `easyhmi-launcher` / `pump-hmi`（RK3506 ARMv7 release 自动 strip）或 host core |
| `run_simulator` | 运行 `snake-core` / `angry-core` 主机确定性测试/仿真，返回 passed/failed 统计 |
| `capture_screenshot` | 通过 ADB 在 RK3506 上运行 LVGL 快照模式（launcher / 游戏 / `pump-hmi`），输出 800x480 PNG 到 `generated/screenshots/`，默认恢复启动器面板；启动器支持 `view`（`page1`、`calendar`、`calculator`、`notes` 等）与 `qa_taps`（如 `tap,113,355;swipe,700,220,100,220`）在快照前跳转/回放交互 |
| `run_ui_test` | 运行验证套件：`core`（两个 core 单测）、`project`（泵工程 12 个行为场景回放，确定性检查）、`protocol`（Modbus/IO/CAN/ADC/PWM/看门狗报告、覆盖率与录制回放零差异闭环）、`conformance`（PC 仿真与 RK3506 `pump-hmi` 自检逐场景比对快照/事件，并回放 12/12 真机录制）、`hardware`（ADB/DRM/触摸/进程/日志检查）、`all` |
| `deploy_device` | 调用构建/部署脚本，推送并启动指定应用（`easyhmi-launcher` / `neon-snake` / `angry-birds` / `pump-hmi`）到 RK3506，验证进程/日志/内存 |
| `validate_project` | 校验设备工程 `project.json` + `device.json` + `logic.json` + `scene.json`：版本、引用、条件、绑定、命令与动作 |
| `compile_project` | 校验并编译设备工程为平台无关 IR v1，默认输出 `examples/pump_rtu/generated/ir.json` |
| `run_behavior_sim` | 运行确定性行为场景：命令、属性、定时器、报警、Modbus RTU/TCP 寄存器/线圈读写、本地 DI/DO、CAN、ADC/PWM、传感器噪声、看门狗重启及超时/丢包/CRC/连接拒绝/离线/总线关闭故障注入 |
| `run_replay_test` | 同一行为场景运行两次并比较快照，验证相同输入产生一致状态结果；场景可包含协议/IO/故障注入 |

## 3. 调用示例（JSON-RPC）

```bash
# 发送 initialize + tools/list 或 tools/call
printf '%s\n' \
'{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"demo","version":"1"}}}' \
'{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"validate_ui","arguments":{"scene":"scenes/angry_birds.json"}}}' \
| ./mcp/easyhmi-mcp
```

典型 OpenGame/Agent 闭环：

1. `get_device_capabilities` → 读取 800x480、触摸、97MB、无浏览器约束
2. `list_components` / `inspect_ui` → 选择/参考已有场景与组件
3. `generate_ui` → 生成场景 DSL 草稿
4. `validate_ui` → 获取结构化错误/警告
5. `validate_project` → 校验 Device / Logic / Scene 模型与引用
6. `compile_project` → 生成 IR v1
7. `run_behavior_sim` / `run_replay_test` → 行为仿真、协议/IO 故障注入与确定性回放
8. `run_simulator` → 跑 core 确定性测试
9. `build_ui` → 交叉编译 RK3506 release
10. `capture_screenshot` → 抓取 LVGL 快照做视觉检查
11. `run_ui_test` → core + project + protocol + conformance + 真机硬件/DRM/触摸检查
12. `deploy_device` → 部署到 `/usr/bin/...` 并启动

## 4. 设计与安全边界

- 仅使用 Python 标准库（无第三方依赖，`/usr/bin/python3` 运行）；stdout 只输出 MCP JSON-RPC，日志写 stderr。
- 工具只允许操作 EasyHMI workspace 内的 scene 路径和白名单应用/脚本，不执行任意 shell 参数。
- `capture_screenshot` / `deploy_device` 需要 ADB 设备连接；DRM Master 独占，工具会先停止旧 DRM 应用（`easyhmi-launcher`/`neon-snake`/`angry-birds`/`snake-game`/`easyhmi-video`/`pump-hmi`）。
- 游戏/桌面场景仍由手写 Rust/LVGL 常量渲染；新垂直切片通过 `easyhmi-compiler` 将 Device + Logic + Scene 编译为 IR v1，运行时设备端使用嵌入的 IR/静态数据，不在设备端解析工程 JSON。
- 适配自 OpenGame 的工作流仅限理念与工具契约，未复制其浏览器运行时或模板代码（见 `agents/skills/easyhmi-game/PROVENANCE.md`）。
