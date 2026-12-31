# 阶段 1 垂直切片：工业 RTU 泵控制器

## 1. 目标与范围

以 `examples/pump_rtu/` 为唯一场景验证“同一份设备模型 + 逻辑 + 场景”在 PC 仿真与 RK3506 真机上的闭环：

- 设备模型：压力/温度/流量/泵运行/过载/通信在线属性，启停/复位/确认报警命令，停机/启动中/运行/故障状态，超压/超温/过载/通信丢失报警
- 业务逻辑：`stopped → starting → running` 定时迁移，启停命令，超压/过载进入 `fault` 并停机，报警确认与无活动报警后 `reset_fault` 恢复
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
│   └── overpressure_fault.json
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
```

真机运行前需停掉占用 DRM 的 `easyhmi-launcher`；演示结束后执行 `/usr/bin/easyhmi-boot` 或重启恢复桌面。

## 4. 验收记录

- 主机单元/集成测试：5 个泵切片测试通过（工程编译、启动停止、超压故障确认复位、双跑确定性回放、命令前置条件与通信报警）
- PC 仿真：`start_stop` 与 `overpressure_fault` 场景均通过，连续两次运行快照/事件完全一致
- 真机：交叉编译的 `pump-hmi` 在 RK3506 上生成 800×480 快照；自动演示从 `stopped → starting → running → fault`，4000ms 时活动报警为 `over_pressure`，退出码 0；随后恢复桌面
- 既有基线：`easyhmi-launcher`、ADB、WiFi、双网口与 CAN 保持可用；启动优化结果见 `docs/boot-optimization.md`

## 5. 已知边界与后续

- 当前仿真覆盖属性注入、命令、定时器、报警和状态断言；传感器噪声、Modbus/CAN 协议故障、掉电/看门狗与录制回放留待阶段 2
- `pump-hmi` 为垂直切片演示程序，未替换现有桌面启动流程；按钮/触摸复用同一 Runtime 命令接口
- 新增工程的 MCP 工具：`validate_project`、`compile_project`、`run_behavior_sim`、`run_replay_test`
