//! Scenario recording, deterministic replay diffing and coverage reports.

use crate::{run_scenario, Scenario, ScenarioResult};
use easyhmi_ir::IrProject;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

pub const RECORDING_SCHEMA_VERSION: &str = "1.0";
pub const REPORT_SCHEMA_VERSION: &str = "1.0";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recording {
    pub schema_version: String,
    pub project: String,
    pub seed: u64,
    pub scenario: Scenario,
    pub expected: ScenarioResult,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DiffItem {
    pub path: String,
    pub expected: Value,
    pub actual: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffReport {
    pub schema_version: String,
    pub ok: bool,
    pub scenario_id: String,
    pub checked_steps: usize,
    pub differences: Vec<DiffItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CoverageReport {
    pub transitions_total: usize,
    pub transitions_visited: Vec<String>,
    pub transitions_missed: Vec<String>,
    pub alarms_total: usize,
    pub alarms_triggered: Vec<String>,
    pub alarms_not_triggered: Vec<String>,
    pub commands_executed: Vec<String>,
    pub states_visited: Vec<String>,
    pub events_total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimReport {
    pub schema_version: String,
    pub scenario_id: String,
    pub ok: bool,
    pub result: ScenarioResult,
    pub coverage: CoverageReport,
}

pub fn record_scenario(
    ir: &IrProject,
    project: &str,
    scenario: &Scenario,
    seed: u64,
) -> Recording {
    let expected = run_scenario(ir, scenario);
    Recording {
        schema_version: RECORDING_SCHEMA_VERSION.to_string(),
        project: project.to_string(),
        seed,
        scenario: scenario.clone(),
        expected,
    }
}

pub fn replay_recording(ir: &IrProject, recording: &Recording) -> DiffReport {
    let actual = run_scenario(ir, &recording.scenario);
    let expected_json = serde_json::to_value(&recording.expected).unwrap_or(Value::Null);
    let actual_json = serde_json::to_value(&actual).unwrap_or(Value::Null);
    let mut differences = Vec::new();
    collect_diffs("", &expected_json, &actual_json, &mut differences, 25);
    DiffReport {
        schema_version: REPORT_SCHEMA_VERSION.to_string(),
        ok: differences.is_empty(),
        scenario_id: recording.scenario.id.clone(),
        checked_steps: recording.expected.steps_run,
        differences,
    }
}

fn collect_diffs(path: &str, expected: &Value, actual: &Value, out: &mut Vec<DiffItem>, limit: usize) {
    if out.len() >= limit || expected == actual {
        return;
    }
    let join = |key: &str| {
        if path.is_empty() {
            key.to_string()
        } else {
            format!("{path}.{key}")
        }
    };
    match (expected, actual) {
        (Value::Object(e), Value::Object(a)) => {
            let mut keys: BTreeSet<&String> = BTreeSet::new();
            keys.extend(e.keys());
            keys.extend(a.keys());
            for key in keys {
                let p = join(key);
                match (e.get(key), a.get(key)) {
                    (Some(ev), Some(av)) => collect_diffs(&p, ev, av, out, limit),
                    (Some(ev), None) => out.push(DiffItem {
                        path: p,
                        expected: ev.clone(),
                        actual: Value::Null,
                    }),
                    (None, Some(av)) => out.push(DiffItem {
                        path: p,
                        expected: Value::Null,
                        actual: av.clone(),
                    }),
                    (None, None) => {}
                }
                if out.len() >= limit {
                    break;
                }
            }
        }
        (Value::Array(e), Value::Array(a)) => {
            let n = e.len().max(a.len());
            for i in 0..n {
                if out.len() >= limit {
                    break;
                }
                let p = format!("{path}[{i}]");
                match (e.get(i), a.get(i)) {
                    (Some(ev), Some(av)) => collect_diffs(&p, ev, av, out, limit),
                    (Some(ev), None) => out.push(DiffItem {
                        path: p,
                        expected: ev.clone(),
                        actual: Value::Null,
                    }),
                    (None, Some(av)) => out.push(DiffItem {
                        path: p,
                        expected: Value::Null,
                        actual: av.clone(),
                    }),
                    (None, None) => {}
                }
            }
        }
        _ => out.push(DiffItem {
            path: if path.is_empty() { "$".to_string() } else { path.to_string() },
            expected: expected.clone(),
            actual: actual.clone(),
        }),
    }
}

pub fn compute_coverage(ir: &IrProject, result: &ScenarioResult) -> CoverageReport {
    let mut transitions_visited = BTreeSet::new();
    let mut alarms_triggered = BTreeSet::new();
    let mut commands_executed = BTreeSet::new();
    let mut states_visited = BTreeSet::new();
    states_visited.insert(result.snapshot.state.clone());
    for ev in &result.snapshot.events {
        match ev.kind.as_str() {
            "state" => {
                states_visited.insert(ev.name.clone());
            }
            "transition" => {
                transitions_visited.insert(ev.name.clone());
                if let Some((_, to)) = ev.detail.split_once(" -> ") {
                    let to = to.split(" via ").next().unwrap_or(to).trim();
                    if !to.is_empty() {
                        states_visited.insert(to.to_string());
                    }
                }
            }
            "alarm_active" => {
                alarms_triggered.insert(ev.name.clone());
            }
            "command" => {
                commands_executed.insert(ev.name.clone());
            }
            _ => {}
        }
    }
    let all_transitions: BTreeSet<String> = ir.logic.transitions.iter().map(|t| t.id.clone()).collect();
    let all_alarms: BTreeSet<String> = ir.device.alarms.keys().cloned().collect();
    let transitions_missed = all_transitions
        .difference(&transitions_visited)
        .cloned()
        .collect::<Vec<_>>();
    let alarms_not_triggered = all_alarms
        .difference(&alarms_triggered)
        .cloned()
        .collect::<Vec<_>>();
    CoverageReport {
        transitions_total: all_transitions.len(),
        transitions_visited: transitions_visited.into_iter().collect(),
        transitions_missed,
        alarms_total: all_alarms.len(),
        alarms_triggered: alarms_triggered.into_iter().collect(),
        alarms_not_triggered,
        commands_executed: commands_executed.into_iter().collect(),
        states_visited: states_visited.into_iter().collect(),
        events_total: result.snapshot.events.len(),
    }
}

pub fn run_report(ir: &IrProject, scenario: &Scenario) -> SimReport {
    let result = run_scenario(ir, scenario);
    let coverage = compute_coverage(ir, &result);
    SimReport {
        schema_version: REPORT_SCHEMA_VERSION.to_string(),
        scenario_id: scenario.id.clone(),
        ok: result.ok,
        result,
        coverage,
    }
}
