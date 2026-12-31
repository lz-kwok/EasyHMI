# Schema 与 IR 版本策略（v1）

## 1. 版本字段

每个工程/模型文件包含 `schema_version`（当前均为 `1.0`）：

| 文件 | Schema | 说明 |
| --- | --- | --- |
| `project.json` | `project-v1.schema.json` | 工程清单、目标平台、模型文件路径与场景列表 |
| `device.json` | `device-model-v1.schema.json` | 设备语义模型 |
| `logic.json` | `logic-model-v1.schema.json` | 状态机、迁移、条件、动作 |
| `scene.json` | `scene-v1.schema.json` | 页面、控件、绑定、交互动作 |
| `generated/ir.json` | `ir-v1.schema.json` | 编译器输出的平台无关 IR，含 `schema_version` 与 `ir_version` |
| `simulation.json` | `sim-config-v1.schema.json` | 仿真 IO/传感器配置（可选，编译进 IR 的 `simulation` 字段） |
| `*.recording.json` | `sim-recording-v1.schema.json` | 确定性输入录制与期望结果，用于重放差异定位 |
| 仿真报告 | `sim-report-v1.schema.json` | 场景结果、覆盖率指标或回放差异报告 |

## 2. 兼容规则

- **1.x 内向后兼容**：只允许新增可选字段；字段语义、已有必填项、枚举取值和条件求值规则不得发生破坏性变化。
- **破坏性变更必须升主版本**：重命名/删除字段、改变默认语义、修改事件命名或状态机求值顺序时，新增 `*-v2.schema.json` 和对应数据结构；编译器显式拒绝未知主版本，不做静默降级。
- 编译器、运行时和仿真器在加载时校验版本，缺失或不受支持的版本直接报错。
- 条件操作符固定为 `==`、`!=`、`>`、`>=`、`<`、`<=`；事件命名约定为 `command.<name>`、`command.<name>.timeout`、`alarm.<name>`、`property.<name>` 和 `timer`。`timeout_ms` 定义的命令在状态定时迁移超过截止时间时触发超时事件。
- 运行时不解析工程 JSON；设备端使用编译后的 IR/静态结构（AOT），避免在嵌入式端引入通用 JSON 解析开销。

## 3. 迁移流程

1. 在 `schemas/` 增加新主版本 Schema，并在 `device-model`/`easyhmi-ir` 增加显式版本类型或迁移函数。
2. 编译器支持读取旧版本并输出最新 IR；迁移必须给出确定性结果和单元测试。
3. 旧版本至少保留一个发布周期的兼容读取；MCP `validate_project` / `compile_project` 返回明确版本错误，不自动猜测。
4. 每次版本冻结需同步更新本文档、Schema 文件、示例工程与回归测试。
