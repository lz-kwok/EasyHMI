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
