//! Deterministic EasyHMI simulator and scenario runner (host/PC).

use easyhmi_ir::IrProject;
use easyhmi_runtime_core::{Runtime, RuntimeSnapshot};
use serde::{Deserialize, Serialize};
use serde_json::Value;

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

pub fn run_scenario(ir: &IrProject, scenario: &Scenario) -> ScenarioResult {
    let mut runtime = Runtime::new(ir);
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
