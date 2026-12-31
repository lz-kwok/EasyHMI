# 阶段 1 垂直切片：工业 RTU 泵控制器

## 1. 目标与范围

以 `examples/pump_rtu/` 为唯一场景验证“同一份设备模型 + 逻辑 + 场景”在 PC 仿真与 RK3506 真机上的闭环：

- 设备模型：压力/温度/流量/泵运行/过载/通信在线属性，启停/复位/确认报警命令，停机/启动中/运行/故障状态，超压/超温/过载/通信丢失报警
- 业务逻辑：`stopped → starting → running` 定时迁移，启停命令，`start` 超时进入 `fault`，超压/过载进入 `fault` 并停机，报警确认与无活动报警后 `reset_fault` 恢复
- UI 场景：页面展示状态、压力、温度、流量、活动报警列表，以及 START/STOP/ACK/RESET 四个按钮
- 协议与诊断：声明 RS485/Modbus RTU 寄存器和线圈映射、启动/故障计数与事件日志意图

## 2. 工程文件

```text
examples/pump_rtu/
├── project.json
├── device.json
├── logic.json
├── scene.json
├── scenarios/
│   ├── start_stop.json
│   ├── overpressure_fault.json
│   ├── parameter_limits.json
│   ├── comm_loss.json
│   ├── alarm_recovery.json
│   ├── modbus_faults.json
│   ├── local_io.json
│   ├── sensor_noise.json
│   ├── modbus_tcp_faults.json
│   ├── can_bus.json
│   ├── adc_pwm.json
│   └── watchdog_restart.json
├── simulation.json          # Modbus/DI-DO/传感器噪声仿真配置（编译进 IR）
└── generated/ir.json       # 由 easyhmi-compiler 生成并提交，供 pump-hmi 静态嵌入
```

Schema 位于 `schemas/device-model-v1.schema.json`、`logic-model-v1.schema.json`、`scene-v1.schema.json`、`ir-v1.schema.json`、`project-v1.schema.json`。

## 3. 构建与验证

```bash
source scripts/env-host.sh
cargo test -p device-model -p easyhmi-ir -p easyhmi-compiler -p easyhmi-runtime-core -p easyhmi-sim
cargo run --quiet -p easyhmi-compiler -- validate --project examples/pump_rtu
cargo run --quiet -p easyhmi-compiler -- compile --project examples/pump_rtu --out examples/pump_rtu/generated/ir.json
cargo run --quiet -p easyhmi-sim -- --project examples/pump_rtu --scenario examples/pump_rtu/scenarios/start_stop.json --replay
```

RK3506 真机：

```bash
source scripts/env-rk3506.sh
cargo build --release --target armv7-unknown-linux-gnueabihf -p pump-hmi
arm-buildroot-linux-gnueabihf-strip target/armv7-unknown-linux-gnueabihf/release/pump-hmi
adb push target/armv7-unknown-linux-gnueabihf/release/pump-hmi /tmp/pump-hmi
adb shell 'chmod +x /tmp/pump-hmi; EASYHMI_AUTO_DEMO=1 EASYHMI_AUTO_EXIT_MS=4000 timeout 8 /tmp/pump-hmi'
# 无 DRM 的确定性自检（与 PC easyhmi-sim 同一场景结果比对）
adb shell 'EASYHMI_SELF_TEST=overpressure_fault /tmp/pump-hmi'
```

真机运行前需停掉占用 DRM 的 `easyhmi-launcher`；演示结束后执行 `/usr/bin/easyhmi-boot` 或重启恢复桌面。`EASYHMI_SELF_TEST=<scenario>` 不初始化 LVGL/DRM，可在桌面运行时直接执行。

MCP 真机链路：

```python
import importlib.util
spec = importlib.util.spec_from_file_location("m", "mcp/easyhmi_mcp.py")
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)
print(m.HANDLERS["run_ui_test"]({"suite": "conformance"}))
print(m.HANDLERS["build_ui"]({"app": "pump-hmi", "target": "rk3506"}))
print(m.HANDLERS["capture_screenshot"]({"game": "pump-hmi"}))
print(m.HANDLERS["deploy_device"]({"app": "pump-hmi"}))
```

## 4. 验收记录

- 主机单元/集成测试：8 个泵切片基础测试 + 8 个阶段 2 仿真测试通过（Modbus RTU/TCP、DI/DO、CAN、ADC/PWM、传感器噪声、看门狗、录制回放差异定位、覆盖率报告等）
- PC 仿真：12 个场景均通过（含 Modbus RTU/TCP、DI/DO、CAN、ADC/PWM、传感器噪声、看门狗重启），连续两次运行快照/事件完全一致；阶段 2 详情见 `docs/stage2-simulation.md`
- PC/RK3506 一致性：`run_ui_test suite=conformance` 在主机 `easyhmi-sim` 与 RK3506 `pump-hmi` 自检上运行同一组 12 个场景，`final_state`、`active_alarms`、`snapshot` 与 `trace` 逐项一致；12/12 真机录制回放 PC 0 差异
- 真机渲染与部署：MCP `capture_screenshot(game=pump-hmi)` 生成 800×480 PNG 到 `generated/screenshots/pump-hmi.png` 并恢复桌面；MCP `deploy_device(app=pump-hmi)` 部署到 `/usr/bin/pump-hmi`，进程运行、VmRSS 约 5.3 MiB
- 真机自动演示：从 `stopped → starting → running → fault`，4000ms 时活动报警为 `over_pressure`，退出码 0
- 既有基线：`easyhmi-launcher` 恢复运行，ADB、显示/触摸、进程日志检查通过；启动优化结果见 `docs/boot-optimization.md`
- 决策门 G1 验收记录见 `docs/g1-acceptance.md`

## 5. 已知边界与后续

- 当前仿真覆盖属性注入、命令超时、定时器、报警、Modbus RTU/TCP、本地 DI/DO、CAN、ADC/PWM、传感器噪声、看门狗重启与录制回放；更长周期现场采集与 UART 等协议留待后续
- `pump-hmi` 为垂直切片演示程序，未替换现有桌面启动流程；按钮/触摸复用同一 Runtime 命令接口；`deploy_device` 测试后需重新启动桌面（`/usr/bin/easyhmi-boot`）
- 新增工程的 MCP 工具：`validate_project`、`compile_project`、`run_behavior_sim`、`run_replay_test`；`build_ui` / `capture_screenshot` / `deploy_device` 白名单已加入 `pump-hmi`
