# EasyHMI 架构边界（v1）

本文档冻结阶段 0/1 的模块职责与依赖方向，目标是在不推翻现有 RK3506 桌面、游戏、视频、MCP 与部署链路的前提下增量演进。

## 1. 分层与依赖方向

```text
Device Model / Logic Model / Scene Model（声明式工程文件）
        │  validate / compile（easyhmi-compiler）
        ▼
Platform-independent IR v1（easyhmi-ir）
        │
        ├── easyhmi-runtime-core（状态机/报警/命令，无 UI、无 Linux、无 LVGL）
        │         ├── easyhmi-sim（PC 虚拟时钟与场景回放）
        │         └── pump-hmi / 未来设备运行时（真机时钟与硬件适配）
        │
        └── UI 绑定（场景场景数据 → LVGL/DRM 渲染，仅提交用户交互意图）
```

依赖必须保持单向：`device-model` 不依赖 IR/Runtime/UI；`easyhmi-ir` 只依赖 `device-model`；`easyhmi-runtime-core` 不依赖 LVGL、Linux、DRM 或文件系统；`easyhmi-sim` 和渲染适配依赖 Runtime，而不是反向依赖。

## 2. 各模块职责

| 模块 | 负责 | 不负责 |
| --- | --- | --- |
| `schemas/device-model-v1.schema.json` | 设备身份、能力、属性、命令、状态、报警、协议、约束、诊断的语义契约 | 具体控件布局、板级驱动细节 |
| `schemas/logic-model-v1.schema.json` | 事件驱动状态迁移、条件、定时器、动作 | 渲染、线程调度、网络 I/O |
| `schemas/scene-v1.schema.json` | 页面/控件/数据绑定/命令动作的声明 | 业务状态与报警判定 |
| `crates/device-model` | 模型反序列化、引用/条件/绑定校验、版本检查 | 编译产物、运行态 |
| `crates/easyhmi-ir` | IR v1 稳定数据结构与序列化 | 依赖具体平台/驱动 |
| `crates/easyhmi-compiler` | Device + Logic + Scene → IR，校验门禁与 CLI | 真机部署、UI 渲染 |
| `crates/easyhmi-runtime-core` | 状态机执行、事件队列、定时器、命令前置条件、报警锁存/确认/复位 | LVGL、输入设备、DRM、协议栈 |
| `crates/easyhmi-sim` | 虚拟时钟、确定性场景执行、断言、双跑回放比对 | 真机 HAL、网络、UI 渲染 |
| `crates/pump-hmi` | RK3506 LVGL/DRM 渲染适配与泵工程演示 | 定义设备语义或状态机规则 |
| `crates/launcher` / 现有游戏/视频 | 既有桌面与回归基线 | 泵工程业务逻辑 |
| `mcp/easyhmi_mcp.py` | 工具协议适配与调用校验/编译/仿真/部署 | 在 Python 内复制一份业务规则 |

## 3. 平台与 HAL 边界

- Runtime Core 只接收“属性变化/命令/事件/时间推进”，输出状态、报警与事件日志。
- PC 仿真使用 `easyhmi-sim` 的确定性虚拟时钟驱动；RK3506 使用实际单调时钟推进，并可按同一场景/输入序列断言结果一致。
- 设备协议（RS485/Modbus/CAN/MQTT）属于后续 HAL/驱动适配层，只把数据转换为属性或事件，不在核心状态机中直接访问设备文件。
- 现有 `easyhmi-launcher`、游戏、视频和 `deploy_device` 白名单链路保持不变；新能力以新 crate 接入。

## 4. 安全与部署门禁

AI 或工具生成的工程必须依次通过：Schema/引用校验 → 编译 IR → 行为仿真与确定性回放 → 人工确认 → 才允许真机部署。禁止绕过编译器直接修改板端业务逻辑。
