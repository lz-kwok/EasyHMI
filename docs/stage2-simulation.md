# 阶段 2：确定性设备行为仿真与验证

日期：2026-12-31  
范围：Modbus RTU/TCP + 本地 DI/DO + CAN + ADC/PWM 虚拟适配层、确定性故障注入、传感器噪声、看门狗重启、录制/回放与真机采集回放、差异定位、覆盖率报告和 MCP 自动化测试闭环。

## 1. 虚拟适配层

`crates/easyhmi-sim/src/protocol.rs` 提供与真实硬件解耦的适配器：

| 组件 | 说明 |
| --- | --- |
| `ModbusRtuSim` | 从 IR 中 `device.protocols` 解析 `holding_register` / `coil` 绑定与缩放系数；支持寄存器/线圈读写、`timeout` / `packet_loss` / `crc_error` 一次性故障队列和持久 `offline` 状态 |
| `ModbusTcpSim` | 复用 Modbus 寄存器/线圈语义，选择 `modbus_tcp` 协议绑定；额外支持 `connection_refused` 故障 |
| `LocalIoSim` | 从 `simulation.io` 解析 DI/DO 通道到 Runtime 属性的映射；DI 写入触发设备输入，DO 读回运行状态 |
| `CanSim` | 解析 `can` 协议帧绑定（`frame_id` + 属性 + bool/number 缩放），支持总线关闭/恢复、未知帧与负载校验 |
| `AdcSim` | 将 ADC 原始计数按 `min/max/resolution` 线性转换为物理量并校验越界 |
| `PwmSim` | 将属性物理量反向映射为 0..100% 占空比，用于输出回读验证 |
| `SensorSim` | 按 `simulation.sensors` 或场景参数，用内置 64 位 LCG + 固定种子生成确定性噪声，按属性 range 截断并支持整数/小数属性 |

仿真配置通过 `project.json` 的 `simulation` 字段引入，Schema 为 `schemas/sim-config-v1.schema.json`，示例为 `examples/pump_rtu/simulation.json`，编译时写入 IR 的 `simulation` 字段，PC 仿真与真机自检共享同一配置。

## 2. 故障注入与场景动作

场景文件在原有 `command` / `set_property` / `expect_*` 基础上新增：

| action | 关键字段 | 作用 |
| --- | --- | --- |
| `modbus_fault` | `transport`: 可选 `tcp`；`fault`: `timeout` / `packet_loss` / `crc_error` / `connection_refused` / `offline` / `online` | 注入下一次 Modbus 事务故障或切换离线状态 |
| `modbus_write_holding` | `transport`, `address`, `value`（0..65535）, `expect` | 写保持寄存器并缩放为属性；`expect` 可断言 `ok` 或具体故障名 |
| `modbus_write_coil` | `transport`, `address`, `value`（bool）, `expect` | 写线圈并更新布尔属性 |
| `modbus_read_holding` / `modbus_read_coil` | `transport`, `address`, `value`（期望原始值）, `expect` | 读回寄存器/线圈并与期望值比对 |
| `can_fault` | `fault`: `bus_off` / `online` | 注入/恢复 CAN 总线关闭 |
| `can_send` | `frame_id`, `value`, `expect`: `ok` / `bus_off` / `unknown_frame` | 发送 CAN 帧并转换为属性，校验故障/未知帧 |
| `adc_write` | `channel`, `value`（原始计数）, `expect`: `ok` / `out_of_range` | 注入 ADC 原始值并转换为物理量 |
| `pwm_read` | `channel`, `value`（期望占空比 %） | 由属性回读 PWM 占空比 |
| `io_set_di` | `channel`, `value`, `expect` | 设置本地 DI 输入 |
| `io_read_di` / `io_read_do` | `channel`, `value` | 读回 DI/DO 状态 |
| `sensor_noise` | `name`, 可选 `amplitude` / `seed` | 对数值属性施加确定性传感器噪声 |
| `watchdog_restart` | 无 | 模拟看门狗复位：重新创建 Runtime 与协议/IO 仿真上下文 |

Phase 2 新增场景：

- `modbus_faults.json`：Modbus RTU 正常写寄存器/线圈，以及超时、CRC 错误、丢包、离线、恢复；故障帧不改变属性且不触发误报警
- `modbus_tcp_faults.json`：Modbus TCP 类似故障覆盖 `timeout`、`connection_refused`、`offline`、`online` 与寄存器读写
- `local_io.json`：过载 DI 触发 fault 并拉低 `pump_running` DO，锁存报警确认清除后复位
- `can_bus.json`：CAN 过载帧触发 fault、bus-off 丢帧、恢复、未知帧、通信丢失帧与确认复位
- `adc_pwm.json`：ADC 原始计数缩放与越界拒绝、PWM 占空比回读
- `sensor_noise.json`：固定种子噪声结果可复现，超幅值噪声按属性 range 截断
- `watchdog_restart.json`：看门狗重启清空运行态/报警/Modbus 离线状态并重新启动成功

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

真机采集回放到 PC：

- RK3506 `pump-hmi` 支持 `EASYHMI_RECORD=<scenario>` 输出与 PC 同格式的 `Recording` JSON
- MCP `run_ui_test suite=conformance` 对每个场景在板端生成录制，拉回 PC 后用 `easyhmi-sim --replay-recording` 重放并检查 0 差异；汇总结果为 `conformance:pump_rtu:board_capture_replay`

## 4. MCP 自动化闭环

`mcp/easyhmi_mcp.py` 扩展：

- `run_behavior_sim` / `run_replay_test` 可直接执行上述全部场景（自动加载 IR 中的 simulation 配置）
- `run_ui_test suite=project` 自动遍历 `examples/pump_rtu/project.json` 的全部 12 个场景并双跑验证确定性
- 新增 `run_ui_test suite=protocol`：对 7 个协议/IO/传感器/ADC/PWM/看门狗场景运行报告并校验覆盖率输出，同时执行一次 `--record` → `--replay-recording` 零差异闭环
- `run_ui_test suite=conformance` 将同一组 12 个场景在 PC `easyhmi-sim` 与 RK3506 `pump-hmi` 自检上比对 `final_state`、`active_alarms`、`snapshot`、`trace`，并额外完成 12/12 真机录制回放 PC 一致性检查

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
| `modbus_tcp_faults.json` | 通过 | 0/7 | 0/4 | 0 | stopped |
| `can_bus.json` | 通过 | 4/7 | 2/4 | 3 | fault,running,starting,stopped |
| `adc_pwm.json` | 通过 | 0/7 | 0/4 | 0 | stopped |
| `watchdog_restart.json` | 通过 | 2/7 | 0/4 | 1 | running,starting,stopped |

全场景合计覆盖 6/7 状态迁移与 4/4 报警；`t_start_timeout` 由集成测试中的命令超时用例覆盖（将启动定时器延长到 2000ms 触发 1000ms 超时）。`run_ui_test suite=protocol` 基线 8/8 通过（7 场景报告 + 录制回放零差异），`conformance` 基线 13/13 通过（12 场景一致 + 真机录制回放 12/12）。

## 6. 已知边界与下一步

- 当前完成 Modbus RTU/TCP、本地 DI/DO、CAN、ADC/PWM、传感器噪声与看门狗重启的基础仿真；UART 丢包/校验错误、长时间现场数据采集、复杂 CAN 信号布局与真实硬件外设抓包留待后续
- 真机采集回放当前通过同一 IR 与场景在板端生成录制再回 PC 重放；真实传感器/外设现场采集链路可在后续 HAL 适配中复用 `Recording` 格式
- 协议仿真在 `easyhmi-sim` 内执行，不改变设备端运行时实时协议栈；后续 HAL/驱动适配应复用同一 `ModbusRtuSim`/`ModbusTcpSim`/`CanSim`/`LocalIoSim`/`AdcSim`/`PwmSim` 语义
