//! Deterministic EasyHMI simulator and scenario runner (host/PC).

use easyhmi_ir::IrProject;
use easyhmi_runtime_core::{Runtime, RuntimeSnapshot};
use protocol::{
    AdcSim, CanSim, LocalIoSim, ModbusError, ModbusFault, ModbusRtuSim, ModbusTcpSim,
    PwmSim, SensorSim,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub mod protocol;
pub mod record;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scenario {
    pub schema_version: String,
    pub id: String,
    #[serde(default)]
    pub description: String,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Step {
    pub at_ms: u64,
    pub action: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub value: Option<Value>,
    #[serde(default)]
    pub expect: Option<String>,
    #[serde(default)]
    pub active: Option<bool>,
    #[serde(default)]
    pub address: Option<u64>,
    #[serde(default)]
    pub channel: Option<String>,
    #[serde(default)]
    pub fault: Option<String>,
    #[serde(default)]
    pub seed: Option<u64>,
    #[serde(default)]
    pub amplitude: Option<f64>,
    #[serde(default)]
    pub transport: Option<String>,
    #[serde(default)]
    pub frame_id: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepTrace {
    pub at_ms: u64,
    pub action: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScenarioResult {
    pub ok: bool,
    pub scenario_id: String,
    pub steps_run: usize,
    pub failures: Vec<String>,
    pub trace: Vec<StepTrace>,
    pub final_state: String,
    pub active_alarms: Vec<String>,
    pub snapshot: RuntimeSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayResult {
    pub ok: bool,
    pub deterministic: bool,
    pub scenario_id: String,
    pub first_ok: bool,
    pub second_ok: bool,
    pub message: String,
}

fn value_eq(a: &Value, b: &Value) -> bool {
    if let (Some(x), Some(y)) = (a.as_f64(), b.as_f64()) {
        return x == y;
    }
    a == b
}

struct SimContext {
    modbus: ModbusRtuSim,
    modbus_tcp: ModbusTcpSim,
    io: LocalIoSim,
    sensors: SensorSim,
    can: CanSim,
    adc: AdcSim,
    pwm: PwmSim,
}

impl SimContext {
    fn new(ir: &IrProject) -> Self {
        Self {
            modbus: ModbusRtuSim::from_ir(ir),
            modbus_tcp: ModbusTcpSim::from_ir_tcp(ir),
            io: LocalIoSim::from_ir(ir),
            sensors: SensorSim::from_ir(ir),
            can: CanSim::from_ir(ir),
            adc: AdcSim::from_ir(ir),
            pwm: PwmSim::from_ir(ir),
        }
    }
}

fn pick_modbus<'a>(sim: &'a mut SimContext, transport: Option<&str>) -> &'a mut ModbusRtuSim {
    match transport {
        Some("tcp") | Some("modbus_tcp") => &mut sim.modbus_tcp,
        _ => &mut sim.modbus,
    }
}

fn modbus_result_str(result: &Result<impl Sized, ModbusError>) -> &'static str {
    match result {
        Ok(_) => "ok",
        Err(e) => e.as_str(),
    }
}

pub fn run_scenario(ir: &IrProject, scenario: &Scenario) -> ScenarioResult {
    let mut runtime = Runtime::new(ir);
    let mut sim = SimContext::new(ir);
    let mut failures = Vec::new();
    let mut trace = Vec::new();
    let mut steps: Vec<(usize, &Step)> = scenario.steps.iter().enumerate().collect();
    steps.sort_by_key(|(idx, s)| (s.at_ms, *idx));
    let mut steps_run = 0usize;
    for (_, step) in steps {
        let at = step.at_ms;
        if let Err(e) = runtime.advance_to(at) {
            failures.push(format!("at {}ms: {e}", at));
            break;
        }
        let mut ok = true;
        let mut detail;
        match step.action.as_str() {
            "command" => {
                let name = step.name.as_deref().unwrap_or("");
                let out = runtime.execute_command(name);
                let expected = step.expect.as_deref().unwrap_or("accepted");
                detail = if (expected == "accepted") != out.accepted {
                    ok = false;
                    format!("expected {expected}, got {:?}", out)
                } else {
                    format!("{:?}", out)
                };
            }
            "set_property" => {
                let name = step.name.as_deref().unwrap_or("");
                let value = step.value.clone().unwrap_or(Value::Null);
                let changed = runtime.set_property(name, value.clone());
                let current = runtime.property(name).cloned();
                detail = format!("property {name}={current:?} changed={changed}");
                if current.is_none() {
                    ok = false;
                }
                match step.expect.as_deref() {
                    Some("accepted") if !changed => {
                        ok = false;
                        detail = format!("{detail}; expected accepted");
                    }
                    Some("rejected") if changed => {
                        ok = false;
                        detail = format!("{detail}; expected rejected");
                    }
                    _ => {}
                }
            }
            "expect_state" => {
                let expected = step.expect.as_deref().or(step.value.as_ref().and_then(|v| v.as_str())).unwrap_or("");
                let actual = runtime.state();
                ok = actual == expected;
                detail = format!("state={actual} expected={expected}");
            }
            "expect_property" => {
                let name = step.name.as_deref().unwrap_or("");
                let expected = step.value.clone().unwrap_or(Value::Null);
                let actual = runtime.property(name).cloned().unwrap_or(Value::Null);
                ok = value_eq(&actual, &expected);
                detail = format!("property {name}={actual} expected={expected}");
            }
            "expect_alarm" => {
                let name = step.name.as_deref().unwrap_or("");
                let expected = step.active.unwrap_or(true);
                let actual = runtime.alarm(name).map(|a| a.active).unwrap_or(false);
                ok = actual == expected;
                detail = format!("alarm {name} active={actual} expected={expected}");
            }
            "expect_no_active_alarms" => {
                let active = runtime.active_alarms();
                ok = active.is_empty();
                detail = format!("active_alarms={active:?}");
            }
            "wait" => {
                detail = format!("advanced to {at}ms");
            }
            "modbus_fault" => {
                let fault_name = step.fault.as_deref().unwrap_or("timeout");
                let modbus = pick_modbus(&mut sim, step.transport.as_deref());
                if fault_name == "online" {
                    modbus.set_offline(false);
                    detail = "modbus online".to_string();
                } else if let Some(fault) = ModbusFault::parse(fault_name) {
                    if fault == ModbusFault::Offline {
                        modbus.set_offline(true);
                        detail = "modbus offline".to_string();
                    } else {
                        modbus.inject_fault(fault);
                        detail = format!("queued modbus fault {fault_name}");
                    }
                } else {
                    ok = false;
                    detail = format!("unknown modbus fault '{fault_name}'");
                }
            }
            "modbus_write_holding" => {
                let address = step.address.unwrap_or(0) as u16;
                let raw = match step.value.as_ref().and_then(|v| v.as_u64()) {
                    Some(raw) if raw <= u16::MAX as u64 => raw as u16,
                    _ => {
                        ok = false;
                        detail = "modbus_write_holding requires value 0..65535".to_string();
                        steps_run += 1;
                        failures.push(format!("at {}ms {}: {}", at, step.action, detail));
                        trace.push(StepTrace {
                            at_ms: at,
                            action: step.action.clone(),
                            ok,
                            detail,
                        });
                        continue;
                    }
                };
                let result = pick_modbus(&mut sim, step.transport.as_deref())
                    .write_holding(&mut runtime, address, raw);
                let actual = modbus_result_str(&result);
                let expected = step.expect.as_deref().unwrap_or("ok");
                ok = actual == expected;
                detail = format!("holding[{address}]={raw} result={actual} expected={expected}");
            }
            "modbus_write_coil" => {
                let address = step.address.unwrap_or(0) as u16;
                let value = step.value.as_ref().and_then(|v| v.as_bool()).unwrap_or(false);
                let result = pick_modbus(&mut sim, step.transport.as_deref())
                    .write_coil(&mut runtime, address, value);
                let actual = modbus_result_str(&result);
                let expected = step.expect.as_deref().unwrap_or("ok");
                ok = actual == expected;
                detail = format!("coil[{address}]={value} result={actual} expected={expected}");
            }
            "modbus_read_holding" => {
                let address = step.address.unwrap_or(0) as u16;
                let expected_result = step.expect.as_deref().unwrap_or("ok");
                let result = pick_modbus(&mut sim, step.transport.as_deref())
                    .read_holding(&runtime, address);
                let actual_result = modbus_result_str(&result);
                match &result {
                    Ok(raw) => {
                        let expected_value = step.value.as_ref().and_then(|v| v.as_u64());
                        ok = expected_result == "ok"
                            && expected_value.map(|v| v == *raw as u64).unwrap_or(true);
                        detail = format!("holding[{address}] raw={raw} expected_value={expected_value:?}");
                    }
                    Err(e) => {
                        ok = expected_result == e.as_str();
                        detail = format!("holding[{address}] result={actual_result} expected={expected_result}");
                    }
                }
            }
            "modbus_read_coil" => {
                let address = step.address.unwrap_or(0) as u16;
                let expected_result = step.expect.as_deref().unwrap_or("ok");
                let result = pick_modbus(&mut sim, step.transport.as_deref())
                    .read_coil(&runtime, address);
                let actual_result = modbus_result_str(&result);
                match &result {
                    Ok(value) => {
                        let expected_value = step.value.as_ref().and_then(|v| v.as_bool());
                        ok = expected_result == "ok"
                            && expected_value.map(|v| v == *value).unwrap_or(true);
                        detail = format!("coil[{address}] value={value} expected_value={expected_value:?}");
                    }
                    Err(e) => {
                        ok = expected_result == e.as_str();
                        detail = format!("coil[{address}] result={actual_result} expected={expected_result}");
                    }
                }
            }
            "io_set_di" => {
                let channel = step.channel.as_deref().unwrap_or("");
                let value = step.value.as_ref().and_then(|v| v.as_bool()).unwrap_or(false);
                match sim.io.set_di(&mut runtime, channel, value) {
                    Ok(changed) => {
                        detail = format!("DI[{channel}]={value} changed={changed}");
                        if let Some(exp) = step.expect.as_deref() {
                            match exp {
                                "accepted" if !changed => ok = false,
                                "rejected" if changed => ok = false,
                                _ => {}
                            }
                        }
                    }
                    Err(e) => {
                        ok = false;
                        detail = e;
                    }
                }
            }
            "io_read_di" => {
                let channel = step.channel.as_deref().unwrap_or("");
                match sim.io.read_di(&runtime, channel) {
                    Ok(value) => {
                        let expected = step.value.as_ref().and_then(|v| v.as_bool());
                        ok = expected.map(|v| v == value).unwrap_or(true);
                        detail = format!("DI[{channel}]={value} expected={expected:?}");
                    }
                    Err(e) => {
                        ok = false;
                        detail = e;
                    }
                }
            }
            "io_read_do" => {
                let channel = step.channel.as_deref().unwrap_or("");
                match sim.io.read_do(&runtime, channel) {
                    Ok(value) => {
                        let expected = step.value.as_ref().and_then(|v| v.as_bool());
                        ok = expected.map(|v| v == value).unwrap_or(true);
                        detail = format!("DO[{channel}]={value} expected={expected:?}");
                    }
                    Err(e) => {
                        ok = false;
                        detail = e;
                    }
                }
            }
            "sensor_noise" => {
                let name = step.name.as_deref().unwrap_or("");
                match sim
                    .sensors
                    .sample(&mut runtime, name, step.amplitude, step.seed)
                {
                    Ok(value) => {
                        detail = format!("sensor[{name}] sampled={value}");
                    }
                    Err(e) => {
                        ok = false;
                        detail = e;
                    }
                }
            }
            "can_fault" => {
                let fault_name = step.fault.as_deref().unwrap_or("bus_off");
                match fault_name {
                    "bus_off" => {
                        sim.can.set_bus_off(true);
                        detail = "can bus_off".to_string();
                    }
                    "online" => {
                        sim.can.set_bus_off(false);
                        detail = "can online".to_string();
                    }
                    _ => {
                        ok = false;
                        detail = format!("unknown can fault '{fault_name}'");
                    }
                }
            }
            "can_send" => {
                let frame_id = step.frame_id.or_else(|| step.address.map(|a| a as u32)).unwrap_or(0);
                let value = step.value.clone().unwrap_or(Value::Null);
                let result = sim.can.send_frame(&mut runtime, frame_id, &value);
                let actual = match &result {
                    Ok(_) => "ok",
                    Err(e) => e.as_str(),
                };
                let expected = step.expect.as_deref().unwrap_or("ok");
                ok = actual == expected;
                detail = format!("can[{frame_id}] value={value} result={actual} expected={expected}");
            }
            "adc_write" => {
                let channel = step.channel.as_deref().unwrap_or("");
                let raw = step.value.as_ref().and_then(|v| v.as_u64());
                let expected = step.expect.as_deref().unwrap_or("ok");
                match raw {
                    Some(raw) => match sim.adc.write_raw(&mut runtime, channel, raw) {
                        Ok(value) => {
                            ok = expected == "ok";
                            detail = format!("ADC[{channel}] raw={raw} -> {value}");
                        }
                        Err(e) => {
                            ok = expected != "ok" && e.contains("out of range");
                            detail = format!("ADC[{channel}] raw={raw} error={e}");
                        }
                    },
                    None => {
                        ok = false;
                        detail = format!("ADC[{channel}] requires numeric raw value");
                    }
                }
            }
            "pwm_read" => {
                let channel = step.channel.as_deref().unwrap_or("");
                match sim.pwm.duty_percent(&runtime, channel) {
                    Ok(value) => {
                        let expected = step.value.as_ref().and_then(|v| v.as_f64());
                        ok = expected.map(|v| (v - value).abs() < 1e-6).unwrap_or(true);
                        detail = format!("PWM[{channel}] duty={value}% expected={expected:?}");
                    }
                    Err(e) => {
                        ok = false;
                        detail = e;
                    }
                }
            }
            "watchdog_restart" => {
                runtime = Runtime::new(ir);
                sim = SimContext::new(ir);
                detail = "watchdog reset: runtime and simulated IO/protocol state reinitialized".to_string();
            }
            other => {
                ok = false;
                detail = format!("unknown action '{other}'");
            }
        }
        steps_run += 1;
        if !ok {
            failures.push(format!("at {}ms {}: {}", at, step.action, detail));
        }
        trace.push(StepTrace {
            at_ms: at,
            action: step.action.clone(),
            ok,
            detail,
        });
    }
    ScenarioResult {
        ok: failures.is_empty(),
        scenario_id: scenario.id.clone(),
        steps_run,
        failures,
        trace,
        final_state: runtime.state().to_string(),
        active_alarms: runtime.active_alarms(),
        snapshot: runtime.snapshot(),
    }
}

pub fn run_replay_test(ir: &IrProject, scenario: &Scenario) -> ReplayResult {
    let first = run_scenario(ir, scenario);
    let second = run_scenario(ir, scenario);
    let first_json = serde_json::to_string(&first.snapshot).unwrap_or_default();
    let second_json = serde_json::to_string(&second.snapshot).unwrap_or_default();
    let deterministic = first_json == second_json;
    let ok = first.ok && second.ok && deterministic;
    ReplayResult {
        ok,
        deterministic,
        scenario_id: scenario.id.clone(),
        first_ok: first.ok,
        second_ok: second.ok,
        message: if ok {
            "replay deterministic and passed".to_string()
        } else if !deterministic {
            "replay diverged between two runs".to_string()
        } else {
            format!("scenario failed: {:?}", first.failures)
        },
    }
}
