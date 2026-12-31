use easyhmi_compiler::compile_project_dir;
use easyhmi_sim::{run_replay_test, run_scenario, Scenario};
use std::path::PathBuf;

fn project_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/pump_rtu")
}

fn load_scenario(rel: &str) -> Scenario {
    let path = project_dir().join(rel);
    let text = std::fs::read_to_string(&path).expect("scenario file");
    serde_json::from_str(&text).expect("scenario json")
}

#[test]
fn pump_project_compiles_and_validates() {
    let compiled = compile_project_dir(&project_dir());
    assert!(compiled.report.valid, "errors: {:?}", compiled.report.errors);
    let ir = compiled.ir.expect("IR");
    assert_eq!(ir.project.id, "pump_rtu");
    assert_eq!(ir.device.id, "pump_controller");
    assert_eq!(ir.logic.initial_state, "stopped");
    assert_eq!(ir.ui.pages.len(), 1);
}

#[test]
fn start_stop_scenario_passes() {
    let compiled = compile_project_dir(&project_dir());
    let ir = compiled.ir.expect("IR");
    let scenario = load_scenario("scenarios/start_stop.json");
    let result = run_scenario(&ir, &scenario);
    assert!(result.ok, "failures: {:?}", result.failures);
    assert_eq!(result.final_state, "stopped");
    assert!(result.active_alarms.is_empty());
}

#[test]
fn overpressure_fault_ack_reset_passes() {
    let compiled = compile_project_dir(&project_dir());
    let ir = compiled.ir.expect("IR");
    let scenario = load_scenario("scenarios/overpressure_fault.json");
    let result = run_scenario(&ir, &scenario);
    assert!(result.ok, "failures: {:?}", result.failures);
    assert_eq!(result.final_state, "stopped");
}

#[test]
fn replay_is_deterministic() {
    let compiled = compile_project_dir(&project_dir());
    let ir = compiled.ir.expect("IR");
    for rel in ["scenarios/start_stop.json", "scenarios/overpressure_fault.json"] {
        let scenario = load_scenario(rel);
        let replay = run_replay_test(&ir, &scenario);
        assert!(replay.ok && replay.deterministic, "replay: {replay:?}");
    }
}

#[test]
fn preconditions_and_warnings_work() {
    let compiled = compile_project_dir(&project_dir());
    let ir = compiled.ir.expect("IR");
    let mut rt = easyhmi_runtime_core::Runtime::new(&ir);
    assert_eq!(rt.state(), "stopped");
    assert!(rt.execute_command("start").accepted);
    rt.advance_to(400).unwrap();
    assert_eq!(rt.state(), "running");
    assert_eq!(rt.property("pump_running").and_then(|v| v.as_bool()), Some(true));
    // start precondition pump_running == false rejects while running
    assert!(!rt.execute_command("start").accepted);
    rt.set_property("comm_online", serde_json::json!(false));
    assert!(rt.alarm("communication_lost").map(|a| a.active).unwrap_or(false));
    assert!(rt.execute_command("stop").accepted);
    assert_eq!(rt.state(), "stopped");
}

#[test]
fn parameter_limits_and_comm_loss_scenarios_pass() {
    let compiled = compile_project_dir(&project_dir());
    let ir = compiled.ir.expect("IR");
    for rel in ["scenarios/parameter_limits.json", "scenarios/comm_loss.json", "scenarios/alarm_recovery.json"] {
        let scenario = load_scenario(rel);
        let result = run_scenario(&ir, &scenario);
        assert!(result.ok, "{rel} failures: {:?}", result.failures);
    }
}

#[test]
fn command_timeout_enters_fault_and_timer_at_deadline_still_completes() {
    let compiled = compile_project_dir(&project_dir());
    let mut ir = compiled.ir.expect("IR");
    // Make the start timer exceed command.start timeout_ms (1000ms).
    let timer = ir
        .logic
        .transitions
        .iter_mut()
        .find(|t| t.id == "t_started")
        .expect("t_started");
    timer.after_ms = Some(2000);
    let mut rt = easyhmi_runtime_core::Runtime::new(&ir);
    assert!(rt.execute_command("start").accepted);
    rt.advance_to(999).unwrap();
    assert_eq!(rt.state(), "starting");
    assert_eq!(rt.property("pump_running").and_then(|v| v.as_bool()), Some(true));
    rt.advance_to(1000).unwrap();
    assert_eq!(rt.state(), "fault");
    assert_eq!(rt.property("pump_running").and_then(|v| v.as_bool()), Some(false));
    assert!(rt.events().iter().any(|e| e.kind == "command_timeout" && e.name == "start"));
    assert!(rt.events().iter().any(|e| e.kind == "transition" && e.name == "t_start_timeout"));

    // A timer due exactly at the timeout deadline wins over the timeout.
    let compiled = compile_project_dir(&project_dir());
    let mut ir = compiled.ir.expect("IR");
    let timer = ir
        .logic
        .transitions
        .iter_mut()
        .find(|t| t.id == "t_started")
        .expect("t_started");
    timer.after_ms = Some(1000);
    let mut rt = easyhmi_runtime_core::Runtime::new(&ir);
    assert!(rt.execute_command("start").accepted);
    rt.advance_to(1000).unwrap();
    assert_eq!(rt.state(), "running");
    assert!(!rt.events().iter().any(|e| e.kind == "command_timeout"));
}

#[test]
fn power_loss_restart_restores_initial_state() {
    let compiled = compile_project_dir(&project_dir());
    let ir = compiled.ir.expect("IR");
    let mut rt = easyhmi_runtime_core::Runtime::new(&ir);
    assert!(rt.execute_command("start").accepted);
    rt.advance_to(400).unwrap();
    assert_eq!(rt.state(), "running");
    rt.set_property("pressure", serde_json::json!(1.2));
    rt.set_property("temperature", serde_json::json!(60.0));
    rt.set_property("flow", serde_json::json!(10.0));
    assert_eq!(rt.property("pump_running").and_then(|v| v.as_bool()), Some(true));

    // Simulate power loss by creating a fresh runtime from the same IR.
    let restarted = easyhmi_runtime_core::Runtime::new(&ir);
    assert_eq!(restarted.now_ms(), 0);
    assert_eq!(restarted.state(), "stopped");
    assert_eq!(restarted.property("pump_running").and_then(|v| v.as_bool()), Some(false));
    assert_eq!(restarted.property("pressure").and_then(|v| v.as_f64()), Some(0.1));
    assert_eq!(restarted.property("temperature").and_then(|v| v.as_f64()), Some(25.0));
    assert_eq!(restarted.property("flow").and_then(|v| v.as_f64()), Some(0.0));
    assert!(restarted.active_alarms().is_empty());
    assert_eq!(restarted.events().len(), 1);
    assert_eq!(restarted.events()[0].kind, "state");
}
