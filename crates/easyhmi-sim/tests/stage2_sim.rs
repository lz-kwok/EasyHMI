use easyhmi_compiler::compile_project_dir;
use easyhmi_runtime_core::Runtime;
use easyhmi_sim::protocol::{validate_simulation_config, LocalIoSim, ModbusError, ModbusFault, ModbusRtuSim, SensorSim};
use easyhmi_sim::record::{compute_coverage, record_scenario, replay_recording, run_report, Recording};
use easyhmi_sim::{run_scenario, Scenario};
use serde_json::json;
use std::path::PathBuf;

fn project_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/pump_rtu")
}

fn load_scenario(rel: &str) -> Scenario {
    let path = project_dir().join(rel);
    let text = std::fs::read_to_string(&path).expect("scenario file");
    serde_json::from_str(&text).expect("scenario json")
}

fn load_ir() -> easyhmi_ir::IrProject {
    let compiled = compile_project_dir(&project_dir());
    assert!(compiled.report.valid, "errors: {:?}", compiled.report.errors);
    compiled.ir.expect("IR")
}

#[test]
fn stage2_protocol_io_and_sensor_scenarios_pass() {
    let ir = load_ir();
    for rel in [
        "scenarios/modbus_faults.json",
        "scenarios/local_io.json",
        "scenarios/sensor_noise.json",
    ] {
        let scenario = load_scenario(rel);
        let result = run_scenario(&ir, &scenario);
        assert!(result.ok, "{rel} failures: {:?}", result.failures);
    }
}

#[test]
fn simulation_config_is_embedded_in_ir_and_valid() {
    let ir = load_ir();
    assert_eq!(ir.simulation.get("schema_version").and_then(|v| v.as_str()), Some("1.0"));
    validate_simulation_config(&ir.simulation).expect("valid simulation config");
    let io = LocalIoSim::from_ir(&ir);
    let rt = Runtime::new(&ir);
    assert_eq!(io.read_do(&rt, "pump_running"), Ok(false));
    assert_eq!(io.read_di(&rt, "overload"), Ok(false));
}

#[test]
fn modbus_sim_scales_registers_and_injects_faults() {
    let ir = load_ir();
    let mut rt = Runtime::new(&ir);
    let mut modbus = ModbusRtuSim::from_ir(&ir);
    assert_eq!(modbus.unit_id(), 1);
    assert!(modbus.write_holding(&mut rt, 0, 80).unwrap());
    assert_eq!(rt.property("pressure").and_then(|v| v.as_f64()), Some(0.8));
    assert_eq!(modbus.read_holding(&rt, 0), Ok(80));

    modbus.inject_fault(ModbusFault::Timeout);
    assert_eq!(modbus.write_holding(&mut rt, 0, 170), Err(ModbusError::Fault(ModbusFault::Timeout)));
    assert_eq!(rt.property("pressure").and_then(|v| v.as_f64()), Some(0.8));
    modbus.inject_fault(ModbusFault::CrcError);
    assert_eq!(modbus.write_coil(&mut rt, 0, true), Err(ModbusError::Fault(ModbusFault::CrcError)));
    assert_eq!(rt.property("pump_running").and_then(|v| v.as_bool()), Some(false));

    modbus.set_offline(true);
    assert_eq!(modbus.read_holding(&rt, 1), Err(ModbusError::Fault(ModbusFault::Offline)));
    modbus.set_offline(false);
    assert!(modbus.write_coil(&mut rt, 0, true).unwrap());
    assert_eq!(modbus.read_coil(&rt, 0), Ok(true));
    assert_eq!(modbus.read_holding(&rt, 999), Err(ModbusError::UnknownAddress));
    assert!(modbus.trace().iter().any(|t| t.fault.as_deref() == Some("timeout")));
}

#[test]
fn local_io_and_sensor_adapters_are_deterministic() {
    let ir = load_ir();
    let mut rt = Runtime::new(&ir);
    let mut io = LocalIoSim::from_ir(&ir);
    assert_eq!(io.set_di(&mut rt, "overload", true), Ok(true));
    assert!(rt.alarm("overload").map(|a| a.active).unwrap_or(false));
    assert_eq!(io.read_di(&rt, "overload"), Ok(true));
    assert_eq!(io.set_di(&mut rt, "missing", true), Err("unknown DI channel 'missing'".to_string()));

    let mut rt_a = Runtime::new(&ir);
    let mut sensors_a = SensorSim::from_ir(&ir);
    let mut rt_b = Runtime::new(&ir);
    let mut sensors_b = SensorSim::from_ir(&ir);
    rt_a.set_property("pressure", json!(0.8));
    rt_b.set_property("pressure", json!(0.8));
    let value_a = sensors_a.sample(&mut rt_a, "pressure", Some(0.01), Some(42)).unwrap();
    let value_b = sensors_b.sample(&mut rt_b, "pressure", Some(0.01), Some(42)).unwrap();
    assert_eq!(value_a, value_b);
    assert_eq!(value_a, 0.7957);
}

#[test]
fn recording_roundtrip_replay_and_diff_localization() {
    let ir = load_ir();
    let scenario = load_scenario("scenarios/modbus_faults.json");
    let recording = record_scenario(&ir, "pump_rtu", &scenario, 42);
    assert!(recording.expected.ok);
    let text = serde_json::to_string_pretty(&recording).unwrap();
    let loaded: Recording = serde_json::from_str(&text).unwrap();
    let diff = replay_recording(&ir, &loaded);
    assert!(diff.ok, "unexpected diffs: {:?}", diff.differences);

    let mut mutated = loaded.clone();
    mutated.expected.final_state = "fault".to_string();
    mutated.expected.snapshot.properties.insert("pressure".to_string(), json!(9.99));
    mutated.expected.snapshot.events[0].detail = "mutated event".to_string();
    let diff = replay_recording(&ir, &mutated);
    assert!(!diff.ok);
    assert!(diff.differences.iter().any(|d| d.path == "final_state"));
    assert!(diff
        .differences
        .iter()
        .any(|d| d.path == "snapshot.properties.pressure"));
    assert!(diff
        .differences
        .iter()
        .any(|d| d.path == "snapshot.events[0].detail"));
}

#[test]
fn report_reports_transition_alarm_and_command_coverage() {
    let ir = load_ir();
    let scenario = load_scenario("scenarios/start_stop.json");
    let report = run_report(&ir, &scenario);
    assert!(report.ok);
    assert_eq!(report.scenario_id, "start_stop");
    assert!(report.coverage.transitions_visited.contains(&"t_start".to_string()));
    assert!(report.coverage.transitions_visited.contains(&"t_started".to_string()));
    assert!(report.coverage.commands_executed.contains(&"start".to_string()));
    assert!(report.coverage.states_visited.contains(&"starting".to_string()));
    assert!(report.coverage.states_visited.contains(&"running".to_string()));

    let scenario = load_scenario("scenarios/overpressure_fault.json");
    let result = run_scenario(&ir, &scenario);
    let coverage = compute_coverage(&ir, &result);
    assert!(coverage.alarms_triggered.contains(&"over_pressure".to_string()));
    assert!(coverage.transitions_visited.contains(&"t_fault_overpressure".to_string()));
    assert!(coverage.transitions_missed.len() <= coverage.transitions_total);
}

#[test]
fn stage2_extended_scenarios_pass() {
    let ir = load_ir();
    for rel in [
        "scenarios/modbus_tcp_faults.json",
        "scenarios/can_bus.json",
        "scenarios/adc_pwm.json",
        "scenarios/watchdog_restart.json",
    ] {
        let scenario = load_scenario(rel);
        let result = run_scenario(&ir, &scenario);
        assert!(result.ok, "{rel} failures: {:?}", result.failures);
    }
}

#[test]
fn modbus_tcp_can_adc_pwm_adapters_work() {
    use easyhmi_sim::protocol::{AdcSim, CanError, CanSim, ModbusTcpSim, PwmSim};

    let ir = load_ir();

    // Modbus TCP shares register semantics and supports connection-refused faults.
    let mut rt = Runtime::new(&ir);
    let mut tcp = ModbusTcpSim::from_ir_tcp(&ir);
    assert_eq!(tcp.unit_id(), 1);
    assert!(tcp.write_holding(&mut rt, 0, 120).unwrap());
    assert_eq!(rt.property("pressure").and_then(|v| v.as_f64()), Some(1.2));
    tcp.inject_fault(ModbusFault::ConnectionRefused);
    assert_eq!(
        tcp.write_coil(&mut rt, 0, true),
        Err(ModbusError::Fault(ModbusFault::ConnectionRefused))
    );
    assert_eq!(rt.property("pump_running").and_then(|v| v.as_bool()), Some(false));
    tcp.set_offline(true);
    assert_eq!(tcp.read_holding(&rt, 0), Err(ModbusError::Fault(ModbusFault::Offline)));
    tcp.set_offline(false);
    assert_eq!(tcp.read_holding(&rt, 0), Ok(120));

    // CAN frames drive boolean properties and support bus-off.
    let mut rt = Runtime::new(&ir);
    let mut can = CanSim::from_ir(&ir);
    assert!(can.send_frame(&mut rt, 257, &json!(true)).unwrap());
    assert!(rt.alarm("overload").map(|a| a.active).unwrap_or(false));
    can.set_bus_off(true);
    assert_eq!(can.send_frame(&mut rt, 258, &json!(false)), Err(CanError::BusOff));
    can.set_bus_off(false);
    assert_eq!(can.send_frame(&mut rt, 999, &json!(true)), Err(CanError::UnknownFrame));
    assert_eq!(can.send_frame(&mut rt, 258, &json!(false)), Ok(true));
    assert!(rt.alarm("communication_lost").map(|a| a.active).unwrap_or(false));

    // ADC raw counts scale into physical range; PWM maps property back to duty.
    let mut rt = Runtime::new(&ir);
    let mut adc = AdcSim::from_ir(&ir);
    let pwm = PwmSim::from_ir(&ir);
    assert_eq!(adc.write_raw(&mut rt, "AIN0", 1365), Ok(1.0));
    assert_eq!(rt.property("pressure").and_then(|v| v.as_f64()), Some(1.0));
    assert!(adc.write_raw(&mut rt, "AIN0", 4096).is_err());
    assert_eq!(adc.write_raw(&mut rt, "AIN1", 0), Ok(-20.0));
    rt.set_property("flow", json!(50.0));
    assert_eq!(pwm.duty_percent(&rt, "PWM0"), Ok(50.0));
    assert!(pwm.duty_percent(&rt, "PWM9").is_err());
}
