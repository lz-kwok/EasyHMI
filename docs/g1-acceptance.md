# 阶段 1 决策门 G1 验收记录

日期：2026-12-31  
工程：`examples/pump_rtu`  
真机：RK3506 Linux 6.1.99 + 800×480 DRM + Goodix evdev 触摸

## 1. 验收目标

同一份 Device Model + Logic Model + Scene Model 编译为 IR v1，在 PC 仿真与 RK3506 真机共享 `easyhmi-runtime-core` 执行；覆盖正常启动、参数设置、命令超时、报警触发/恢复、越界输入、通信丢失、掉电重启，并保持现有桌面与应用无回归。

## 2. 已补齐的自动化覆盖

| 验收项 | 实现/测试 | 结果 |
| --- | --- | --- |
| 正常启动/停止 | `start_stop.json` + 集成测试 | 通过 |
| 参数设置 | `parameter_limits.json` + 集成测试 | 通过 |
| 越界输入 | `parameter_limits.json`：压力 4.0MPa、温度 -50℃ 被拒绝且原值保持 | 通过 |
| 命令超时 | 运行时按 `timeout_ms` 调度 `command.<name>.timeout`；`t_started` 延后到 2000ms 时 1000ms 进入 fault；定时器恰在截止时间完成时优先于超时 | 通过 |
| 报警触发/恢复 | `overpressure_fault.json`、`alarm_recovery.json`：非锁存超温自动清除；锁存超压清除条件后仍需 ACK，再 `reset_fault` | 通过 |
| 通信丢失 | `comm_loss.json`：运行中 `comm_online=false` 触发 warning 报警，恢复后自动清除且状态保持 running | 通过 |
| 掉电重启 | 集成测试重新从 IR 创建 Runtime：时间、状态、属性、报警恢复初始值 | 通过 |
| 确定性回放 | MCP `run_ui_test suite=project` 对 5 个场景双跑比较 | 5/5 通过 |
| PC/真机一致性 | MCP `run_ui_test suite=conformance`：主机 `easyhmi-sim` 与 RK3506 `pump-hmi` 自检逐场景比对 `final_state`、`active_alarms`、`snapshot`、`trace` | 5/5 完全一致 |
| 真机渲染/截图 | MCP `capture_screenshot(game=pump-hmi)` 生成 800×480 PNG 并恢复桌面 | 通过 |
| 真机部署 | MCP `deploy_device(app=pump-hmi)` 部署到 `/usr/bin/pump-hmi`，进程存活，VmRSS 约 5.3 MiB | 通过 |
| 既有基线无回归 | `easyhmi-launcher` 恢复运行；`run_ui_test suite=hardware` 显示/触摸/进程/日志检查 | 通过 |

## 3. 关键命令与证据

```text
cargo test -p device-model -p easyhmi-ir -p easyhmi-compiler -p easyhmi-runtime-core -p easyhmi-sim
  -> pump_vertical_slice: 8 passed; 0 failed
run_ui_test suite=project
  -> 5/5 replay deterministic and passed
run_ui_test suite=conformance
  -> 5/5 identical snapshot/events
capture_screenshot game=pump-hmi
  -> generated/screenshots/pump-hmi.png (800x480)
deploy_device app=pump-hmi
  -> /usr/bin/pump-hmi running, VmRSS ~5.3 MiB
run_ui_test suite=hardware
  -> display+touch pass, drm_process pass, logs pass
```

## 4. 结论与后续

阶段 1 计划中的 G1 验收缺口已补齐，垂直切片在 PC 与 RK3506 上行为一致、自动化回归通过且现有桌面基线无回退。

下一步按计划进入阶段 2：为 `easyhmi-sim` 增加 Modbus RTU + 本地 DI/DO 虚拟适配层、超时/丢包/CRC/离线/传感器噪声故障注入、事件录制回放与测试报告，再接入 MCP 自动化闭环。
