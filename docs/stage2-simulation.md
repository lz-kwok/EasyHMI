# 阶段 2：确定性设备行为仿真与验证（第一阶段）

日期：2026-12-31  
范围：Modbus RTU + 本地 DI/DO 虚拟适配层、确定性故障注入、传感器噪声、录制/回放、差异定位、覆盖率报告与 MCP 自动化测试闭环。

## 1. 虚拟适配层

`crates/easyhmi-sim/src/protocol.rs` 提供与真实硬件解耦的适配器：

| 组件 | 说明 |
| --- | --- |
| `ModbusRtuSim` | 从 IR 中 `device.protocols` 解析 `holding_register` / `coil` 绑定与缩放系数；支持寄存器/线圈读写、`timeout` / `packet_loss` / `crc_error` 一次性故障队列和持久 `offline` 状态 |
| `LocalIoSim` | 从 `simulation.io` 解析 DI/DO 通道到 Runtime 属性的映射；DI 写入触发设备输入，DO 读回运行状态 |
| `SensorSim` | 按 `simulation.sensors` 或场景参数，用内置 64 位 LCG + 固定种子生成确定性噪声，按属性 range 截断并支持整数/小数属性 |

仿真配置通过 `project.json` 的 `simulation` 字段引入，Schema 为 `schemas/sim-config-v1.schema.json`，示例为 `examples/pump_rtu/simulation.json`，编译时写入 IR 的 `simulation` 字段，PC 仿真与真机自检共享同一配置。

## 2. 故障注入与场景动作

场景文件在原有 `command` / `set_property` / `expect_*` 基础上新增：

| action | 关键字段 | 作用 |
| --- | --- | --- |
| `modbus_fault` | `fault`: `timeout` / `packet_loss` / `crc_error` / `offline` / `online` | 注入下一次 Modbus 事务故障或切换离线状态 |
| `modbus_write_holding` | `address`, `value`（0..65535）, `expect` | 写保持寄存器并缩放为属性；`expect` 可断言 `ok` 或具体故障名 |
| `modbus_write_coil` | `address`, `value`（bool）, `expect` | 写线圈并更新布尔属性 |
| `modbus_read_holding` / `modbus_read_coil` | `address`, `value`（期望原始值）, `expect` | 读回寄存器/线圈并与期望值比对 |
| `io_set_di` | `channel`, `value`, `expect` | 设置本地 DI 输入 |
| `io_read_di` / `io_read_do` | `channel`, `value` | 读回 DI/DO 状态 |
| `sensor_noise` | `name`, 可选 `amplitude` / `seed` | 对数值属性施加确定性传感器噪声 |

新增场景：

- `modbus_faults.json`：正常写寄存器/线圈，以及超时、CRC 错误、丢包、离线、恢复；故障帧不改变属性且不触发误报警
- `local_io.json`：过载 DI 触发 fault 并拉低 `pump_running` DO，锁存报警确认清除后复位
- `sensor_noise.json`：固定种子噪声结果可复现，超幅值噪声按属性 range 截断

## 3. 录制、回放差异与覆盖率

`crates/easyhmi-sim/src/record.rs` 提供：

- `Recording`（Schema：`schemas/sim-recording-v1.schema.json`）：保存 `schema_version`、`project`、`seed`、完整 `scenario` 输入序列与 `expected` 运行结果/事件
- `replay_recording`：重新执行输入序列，对比完整结果并输出结构化 `DiffReport`；通过递归 JSON 差异定位到具体路径，例如 `final_state`、`snapshot.properties.pressure`、`snapshot.events[0].detail`
- `compute_coverage` / `SimReport`（Schema：`schemas/sim-report-v1.schema.json`）：统计状态迁移访问/遗漏、报警触发/未触发、命令执行、访问状态、事件总数
- `run_report`：输出带覆盖率指标的仿真报告

CLI 用法：

```bash
source scripts/env-host.sh
cargo run --quiet -p easyhmi-sim -- --project examples/pump_rtu \
  --scenario examples/pump_rtu/scenarios/start_stop.json --report
cargo run --quiet -p easyhmi-sim -- --project examples/pump_rtu \
  --scenario examples/pump_rtu/scenarios/modbus_faults.json \
  --record /tmp/opencode/modbus.recording.json
cargo run --quiet -p easyhmi-sim -- --project examples/pump_rtu \
  --replay-recording /tmp/opencode/modbus.recording.json
```

录制/回放差异报告使用同一格式，`ok=true` 表示记录与重放完全一致；`differences` 为空。可通过修改录制文件中的 `expected` 字段验证差异定位。

## 4. MCP 自动化闭环

`mcp/easyhmi_mcp.py` 扩展：

- `run_behavior_sim` / `run_replay_test` 可直接执行上述新场景（自动加载 IR 中的 simulation 配置）
- `run_ui_test suite=project` 自动遍历 `examples/pump_rtu/project.json` 的全部 8 个场景并双跑验证确定性
- 新增 `run_ui_test suite=protocol`：对 `modbus_faults`、`local_io`、`sensor_noise` 运行报告并校验覆盖率输出，同时执行一次 `--record` → `--replay-recording` 零差异闭环
- `run_ui_test suite=conformance` 将同一组 8 个场景在 PC `easyhmi-sim` 与 RK3506 `pump-hmi` 自检上比对 `final_state`、`active_alarms`、`snapshot`、`trace`

示例：

```python
import importlib.util
spec = importlib.util.spec_from_file_location("m", "mcp/easyhmi_mcp.py")
m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
print(m.HANDLERS["run_ui_test"]({"suite": "protocol"}))
print(m.HANDLERS["run_ui_test"]({"suite": "all"}))
```

## 5. 基线报告（2026-12-31）

| 场景 | 结果 | 迁移覆盖 | 报警覆盖 | 命令执行数 | 访问状态 |
| --- | --- | ---: | ---: | ---: | --- |
| `start_stop.json` | 通过 | 3/7 | 0/4 | 2 | running,starting,stopped |
| `overpressure_fault.json` | 通过 | 4/7 | 1/4 | 3 | fault,running,starting,stopped |
| `parameter_limits.json` | 通过 | 0/7 | 0/4 | 0 | stopped |
| `comm_loss.json` | 通过 | 3/7 | 1/4 | 2 | running,starting,stopped |
| `alarm_recovery.json` | 通过 | 4/7 | 2/4 | 3 | fault,running,starting,stopped |
| `modbus_faults.json` | 通过 | 0/7 | 0/4 | 0 | stopped |
| `local_io.json` | 通过 | 4/7 | 1/4 | 3 | fault,running,starting,stopped |
| `sensor_noise.json` | 通过 | 0/7 | 0/4 | 0 | stopped |

全场景合计覆盖 6/7 状态迁移与 4/4 报警；`t_start_timeout` 由集成测试中的命令超时用例覆盖（将启动定时器延长到 2000ms 触发 1000ms 超时）。`run_ui_test suite=protocol` 基线 4/4 通过，录制回放 0 差异。

## 6. 已知边界与下一步

- 当前完成 Modbus RTU + 本地 DI/DO 示例与确定性故障注入；Modbus TCP、CAN、UART 校验错误、ADC/PWM、看门狗/重启与协议抓包回放留待后续补充
- 真机采集数据回放到 PC 仿真的链路尚未接入，当前一致性验证使用共享 IR + 场景自检
- 协议仿真在 `easyhmi-sim` 内执行，不改变设备端运行时实时协议栈；后续 HAL/驱动适配应复用同一 `ModbusRtuSim`/`LocalIoSim` 语义
