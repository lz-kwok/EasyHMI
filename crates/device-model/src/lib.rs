//! EasyHMI device semantic model, logic model and scene model (v1).
//!
//! This crate is platform-independent and does not depend on LVGL, Linux or any
//! rendering backend. It provides the typed data model used by the compiler,
//! runtime core, simulator and MCP validation tools.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub const DEVICE_SCHEMA_VERSION: &str = "1.0";
pub const LOGIC_SCHEMA_VERSION: &str = "1.0";
pub const SCENE_SCHEMA_VERSION: &str = "1.0";
pub const PROJECT_SCHEMA_VERSION: &str = "1.0";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ValidationReport {
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

impl ValidationReport {
    pub fn new() -> Self {
        Self {
            valid: true,
            errors: Vec::new(),
            warnings: Vec::new(),
        }
    }
    pub fn error(&mut self, msg: impl Into<String>) {
        self.valid = false;
        self.errors.push(msg.into());
    }
    pub fn warn(&mut self, msg: impl Into<String>) {
        self.warnings.push(msg.into());
    }
    pub fn merge(&mut self, other: ValidationReport) {
        if !other.valid {
            self.valid = false;
        }
        self.errors.extend(other.errors);
        self.warnings.extend(other.warnings);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProjectManifest {
    pub schema_version: String,
    pub id: String,
    pub name: String,
    pub target: String,
    pub device: String,
    pub logic: String,
    pub scene: String,
    #[serde(default)]
    pub scenarios: Vec<String>,
    #[serde(default)]
    pub simulation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DeviceModel {
    pub schema_version: String,
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub identity: Identity,
    #[serde(default)]
    pub capabilities: Vec<Capability>,
    #[serde(default)]
    pub properties: BTreeMap<String, PropertyDef>,
    #[serde(default)]
    pub commands: BTreeMap<String, CommandDef>,
    #[serde(default)]
    pub states: Vec<StateDef>,
    #[serde(default)]
    pub alarms: BTreeMap<String, AlarmDef>,
    #[serde(default)]
    pub protocols: BTreeMap<String, ProtocolDef>,
    #[serde(default)]
    pub diagnostics: Value,
    #[serde(default)]
    pub constraints: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Identity {
    #[serde(default)]
    pub vendor: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub hardware_version: String,
    #[serde(default)]
    pub firmware_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Capability {
    pub id: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PropertyDef {
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub access: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub initial: Value,
    #[serde(default)]
    pub range: Option<Range>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Range {
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CommandDef {
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub args: Value,
    #[serde(default)]
    pub preconditions: Vec<Condition>,
    #[serde(default)]
    pub timeout_ms: Option<u64>,
    #[serde(default)]
    pub result: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StateDef {
    pub id: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AlarmDef {
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub severity: String,
    #[serde(default)]
    pub condition: Condition,
    #[serde(default)]
    pub latched: bool,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub recovery: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProtocolDef {
    pub transport: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub config: Value,
    #[serde(default)]
    pub bindings: Vec<Value>,
}

/// Structured deterministic condition.
///
/// Forms:
/// - `{ "property": "pressure", "op": ">", "value": 1.5 }`
/// - `{ "state": "running" }`
/// - `{ "alarm": "over_pressure", "active": true }`
/// - `{ "no_active_alarms": true }`
/// - `{ "all": [ ... ] }`, `{ "any": [ ... ] }`, `{ "not": { ... } }`
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Condition {
    #[serde(default)]
    pub property: Option<String>,
    #[serde(default)]
    pub op: Option<String>,
    #[serde(default)]
    pub value: Option<Value>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub alarm: Option<String>,
    #[serde(default)]
    pub active: Option<bool>,
    #[serde(default)]
    pub no_active_alarms: Option<bool>,
    #[serde(default)]
    pub all: Option<Vec<Condition>>,
    #[serde(default)]
    pub any: Option<Vec<Condition>>,
    #[serde(default)]
    pub not: Option<Box<Condition>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LogicModel {
    pub schema_version: String,
    pub id: String,
    pub device_id: String,
    pub initial_state: String,
    #[serde(default)]
    pub transitions: Vec<Transition>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FromStates {
    One(String),
    Many(Vec<String>),
}

impl Default for FromStates {
    fn default() -> Self {
        FromStates::One(String::new())
    }
}

impl FromStates {
    pub fn contains(&self, state: &str) -> bool {
        match self {
            FromStates::One(s) => s == "*" || s == state,
            FromStates::Many(v) => v.iter().any(|s| s == "*" || s == state),
        }
    }
    pub fn states(&self) -> Vec<String> {
        match self {
            FromStates::One(s) => vec![s.clone()],
            FromStates::Many(v) => v.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Transition {
    pub id: String,
    #[serde(default)]
    pub from: FromStates,
    pub to: String,
    pub on: String,
    #[serde(default)]
    pub after_ms: Option<u64>,
    #[serde(default)]
    pub condition: Option<Condition>,
    #[serde(default)]
    pub actions: Vec<Action>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    SetProperty { property: String, value: Value },
    EmitEvent { name: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SceneModel {
    pub schema_version: String,
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub viewport: Viewport,
    #[serde(default)]
    pub pages: Vec<Page>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Page {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub widgets: Vec<Widget>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Widget {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub binding: String,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub action: String,
}

pub fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, String> {
    let text = fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    serde_json::from_str(&text)
        .map_err(|e| format!("invalid JSON in {}: {e}", path.display()))
}

pub fn load_project(
    dir: &Path,
) -> Result<(ProjectManifest, DeviceModel, LogicModel, SceneModel), Vec<String>> {
    let manifest_path = dir.join("project.json");
    let manifest: ProjectManifest =
        read_json(&manifest_path).map_err(|e| vec![e])?;
    let mut errors = Vec::new();
    let device = read_json::<DeviceModel>(&dir.join(&manifest.device)).map_err(|e| errors.push(e));
    let logic = read_json::<LogicModel>(&dir.join(&manifest.logic)).map_err(|e| errors.push(e));
    let scene = read_json::<SceneModel>(&dir.join(&manifest.scene)).map_err(|e| errors.push(e));
    match (device, logic, scene) {
        (Ok(d), Ok(l), Ok(s)) if errors.is_empty() => Ok((manifest, d, l, s)),
        _ => Err(errors),
    }
}

pub fn validate_manifest(m: &ProjectManifest) -> ValidationReport {
    let mut r = ValidationReport::new();
    if m.schema_version != PROJECT_SCHEMA_VERSION {
        r.error(format!("project.schema_version must be {PROJECT_SCHEMA_VERSION}"));
    }
    for (name, value) in [
        ("id", &m.id),
        ("name", &m.name),
        ("target", &m.target),
        ("device", &m.device),
        ("logic", &m.logic),
        ("scene", &m.scene),
    ] {
        if value.trim().is_empty() {
            r.error(format!("project.{name} must not be empty"));
        }
    }
    if let Some(sim) = &m.simulation {
        if sim.trim().is_empty() {
            r.error("project.simulation must not be empty when present");
        }
    }
    r
}

pub fn load_simulation(dir: &Path, manifest: &ProjectManifest) -> Result<Value, String> {
    match &manifest.simulation {
        Some(rel) if !rel.trim().is_empty() => {
            let value: Value = read_json(&dir.join(rel))?;
            if !value.is_null()
                && value.get("schema_version").and_then(|v| v.as_str()) != Some("1.0")
            {
                return Err(format!("{}: simulation.schema_version must be 1.0", rel));
            }
            Ok(value)
        }
        _ => Ok(Value::Null),
    }
}

pub fn validate_condition(
    cond: &Condition,
    device: &DeviceModel,
    path: &str,
    report: &mut ValidationReport,
) {
    let mut forms = 0usize;
    if cond.property.is_some() {
        forms += 1;
        let prop = cond.property.as_deref().unwrap_or("");
        if !device.properties.contains_key(prop) {
            report.error(format!("{path}: unknown property '{prop}'"));
        }
        match cond.op.as_deref() {
            Some(op @ ("==" | "!=" | ">" | ">=" | "<" | "<=")) => {
                if op != "==" && op != "!=" && !matches!(device.properties.get(prop).map(|p| p.kind.as_str()), Some("number" | "integer")) {
                    report.warn(format!("{path}: operator {op} used on non-numeric property '{prop}'"));
                }
            }
            Some(op) => report.error(format!("{path}: unsupported operator '{op}'")),
            None => report.error(format!("{path}: property condition requires 'op'")),
        }
        if cond.value.is_none() {
            report.error(format!("{path}: property condition requires 'value'"));
        }
    }
    if cond.state.is_some() {
        forms += 1;
        let st = cond.state.as_deref().unwrap_or("");
        if !device.states.iter().any(|s| s.id == st) {
            report.error(format!("{path}: unknown state '{st}'"));
        }
    }
    if cond.alarm.is_some() {
        forms += 1;
        let alarm = cond.alarm.as_deref().unwrap_or("");
        if !device.alarms.contains_key(alarm) {
            report.error(format!("{path}: unknown alarm '{alarm}'"));
        }
        if cond.active.is_none() {
            report.error(format!("{path}: alarm condition requires 'active'"));
        }
    }
    if cond.no_active_alarms == Some(true) {
        forms += 1;
    }
    if let Some(items) = &cond.all {
        forms += 1;
        if items.is_empty() {
            report.error(format!("{path}.all must not be empty"));
        }
        for (i, c) in items.iter().enumerate() {
            validate_condition(c, device, &format!("{path}.all[{i}]"), report);
        }
    }
    if let Some(items) = &cond.any {
        forms += 1;
        if items.is_empty() {
            report.error(format!("{path}.any must not be empty"));
        }
        for (i, c) in items.iter().enumerate() {
            validate_condition(c, device, &format!("{path}.any[{i}]"), report);
        }
    }
    if let Some(c) = &cond.not {
        forms += 1;
        validate_condition(c, device, &format!("{path}.not"), report);
    }
    if forms != 1 {
        report.error(format!("{path}: condition must contain exactly one form (found {forms})"));
    }
}

pub fn validate_device(device: &DeviceModel) -> ValidationReport {
    let mut r = ValidationReport::new();
    if device.schema_version != DEVICE_SCHEMA_VERSION {
        r.error(format!("device.schema_version must be {DEVICE_SCHEMA_VERSION}"));
    }
    if device.id.trim().is_empty() {
        r.error("device.id must not be empty");
    }
    if device.identity.vendor.trim().is_empty() || device.identity.model.trim().is_empty() {
        r.error("device.identity.vendor/model must not be empty");
    }
    if device.states.is_empty() {
        r.error("device.states must not be empty");
    }
    let mut state_ids = BTreeSet::new();
    for s in &device.states {
        if s.id.trim().is_empty() {
            r.error("device.states contains empty id");
        } else if !state_ids.insert(s.id.clone()) {
            r.error(format!("device.states duplicate id '{}'", s.id));
        }
    }
    for (name, p) in &device.properties {
        if !matches!(p.kind.as_str(), "number" | "integer" | "boolean" | "string") {
            r.error(format!("property '{name}' has invalid type '{}'", p.kind));
        }
        if !matches!(p.access.as_str(), "read" | "write" | "read_write") {
            r.error(format!("property '{name}' has invalid access '{}'", p.access));
        }
        if p.initial.is_null() {
            r.error(format!("property '{name}' requires an initial value"));
        } else {
            let type_ok = match p.kind.as_str() {
                "number" => p.initial.is_number(),
                "integer" => p.initial.is_i64() || p.initial.is_u64(),
                "boolean" => p.initial.is_boolean(),
                "string" => p.initial.is_string(),
                _ => true,
            };
            if !type_ok {
                r.error(format!("property '{name}' initial value does not match type '{}'", p.kind));
            }
        }
        if let Some(range) = &p.range {
            if range.min > range.max {
                r.error(format!("property '{name}' range min > max"));
            }
            if let Some(n) = p.initial.as_f64() {
                if n < range.min || n > range.max {
                    r.error(format!("property '{name}' initial value {n} outside range"));
                }
            }
        }
    }
    for (name, cmd) in &device.commands {
        for (i, c) in cmd.preconditions.iter().enumerate() {
            validate_condition(c, device, &format!("command.{name}.preconditions[{i}]"), &mut r);
        }
    }
    for (name, alarm) in &device.alarms {
        if alarm.code.trim().is_empty() {
            r.error(format!("alarm '{name}' requires code"));
        }
        if !matches!(alarm.severity.as_str(), "info" | "warning" | "error" | "critical") {
            r.error(format!("alarm '{name}' has invalid severity '{}'", alarm.severity));
        }
        validate_condition(&alarm.condition, device, &format!("alarm.{name}.condition"), &mut r);
    }
    let mut cap_ids = BTreeSet::new();
    for cap in &device.capabilities {
        if cap.id.trim().is_empty() {
            r.warn("capability with empty id");
        } else if !cap_ids.insert(cap.id.clone()) {
            r.warn(format!("duplicate capability '{}'", cap.id));
        }
    }
    for (name, proto) in &device.protocols {
        if proto.transport.trim().is_empty() {
            r.error(format!("protocol '{name}' requires transport"));
        }
        for (i, b) in proto.bindings.iter().enumerate() {
            if let Some(p) = b.get("property").and_then(|v| v.as_str()) {
                if !device.properties.contains_key(p) {
                    r.error(format!("protocol '{name}' binding[{i}] unknown property '{p}'"));
                }
            }
        }
    }
    r
}

pub fn validate_logic(logic: &LogicModel, device: &DeviceModel) -> ValidationReport {
    let mut r = ValidationReport::new();
    if logic.schema_version != LOGIC_SCHEMA_VERSION {
        r.error(format!("logic.schema_version must be {LOGIC_SCHEMA_VERSION}"));
    }
    if logic.id.trim().is_empty() {
        r.error("logic.id must not be empty");
    }
    if logic.device_id != device.id {
        r.error(format!("logic.device_id '{}' does not match device.id '{}'", logic.device_id, device.id));
    }
    let state_ids: BTreeSet<&str> = device.states.iter().map(|s| s.id.as_str()).collect();
    if !state_ids.contains(logic.initial_state.as_str()) {
        r.error(format!("logic.initial_state '{}' is not a device state", logic.initial_state));
    }
    let mut transition_ids = BTreeSet::new();
    let mut handled_commands = BTreeSet::new();
    for t in &logic.transitions {
        if t.id.trim().is_empty() {
            r.error("transition requires id");
        } else if !transition_ids.insert(t.id.clone()) {
            r.error(format!("duplicate transition id '{}'", t.id));
        }
        for from in t.from.states() {
            if from != "*" && !state_ids.contains(from.as_str()) {
                r.error(format!("transition '{}': unknown from state '{from}'", t.id));
            }
        }
        if !state_ids.contains(t.to.as_str()) {
            r.error(format!("transition '{}': unknown to state '{}'", t.id, t.to));
        }
        if t.on.trim().is_empty() {
            r.error(format!("transition '{}': on must not be empty", t.id));
        }
        if let Some(rest) = t.on.strip_prefix("command.") {
            if let Some(cmd_name) = rest.strip_suffix(".timeout") {
                if !device.commands.contains_key(cmd_name) {
                    r.error(format!("transition '{}': unknown timeout command '{cmd_name}'", t.id));
                }
            } else if !device.commands.contains_key(rest) {
                r.error(format!("transition '{}': unknown command '{rest}'", t.id));
            } else {
                handled_commands.insert(rest.to_string());
            }
        } else if let Some(rest) = t.on.strip_prefix("alarm.") {
            if !device.alarms.contains_key(rest) {
                r.error(format!("transition '{}': unknown alarm '{rest}'", t.id));
            }
        } else if let Some(rest) = t.on.strip_prefix("property.") {
            if !device.properties.contains_key(rest) {
                r.error(format!("transition '{}': unknown property '{rest}'", t.id));
            }
        } else if t.on == "timer" {
            if t.after_ms.is_none() {
                r.error(format!("transition '{}': timer transition requires after_ms", t.id));
            }
        }
        if let Some(c) = &t.condition {
            validate_condition(c, device, &format!("transition.{}.condition", t.id), &mut r);
        }
        for (i, a) in t.actions.iter().enumerate() {
            match a {
                Action::SetProperty { property, .. } => {
                    if !device.properties.contains_key(property) {
                        r.error(format!("transition '{}'.actions[{i}]: unknown property '{property}'", t.id));
                    }
                }
                Action::EmitEvent { name } => {
                    if name.trim().is_empty() {
                        r.error(format!("transition '{}'.actions[{i}]: emit_event requires name", t.id));
                    }
                }
            }
        }
    }
    for name in device.commands.keys() {
        if name != "acknowledge_alarm" && !handled_commands.contains(name) {
            r.warn(format!("command '{name}' has no transition handler"));
        }
    }
    r
}

pub fn validate_scene(scene: &SceneModel, device: &DeviceModel, logic: &LogicModel) -> ValidationReport {
    let mut r = ValidationReport::new();
    if scene.schema_version != SCENE_SCHEMA_VERSION {
        r.error(format!("scene.schema_version must be {SCENE_SCHEMA_VERSION}"));
    }
    if scene.viewport.width == 0 || scene.viewport.height == 0 {
        r.error("scene.viewport width/height must be positive");
    }
    if scene.pages.is_empty() {
        r.error("scene.pages must not be empty");
    }
    let mut page_ids = BTreeSet::new();
    let _ = logic;
    for page in &scene.pages {
        if page.id.trim().is_empty() {
            r.error("scene page id must not be empty");
        } else if !page_ids.insert(page.id.clone()) {
            r.error(format!("duplicate scene page id '{}'", page.id));
        }
        let mut widget_ids = BTreeSet::new();
        for w in &page.widgets {
            let path = format!("scene.page[{}].widget[{}]", page.id, w.id);
            if !widget_ids.insert(w.id.clone()) {
                r.error(format!("{path}: duplicate widget id"));
            }
            if !matches!(w.kind.as_str(), "label" | "value" | "status" | "button" | "alarm_list") {
                r.error(format!("{path}: unsupported widget type '{}'", w.kind));
            }
            if !w.binding.is_empty() {
                let ok = if w.binding == "state" || w.binding == "alarms.active" {
                    true
                } else if let Some(p) = w.binding.strip_prefix("property.") {
                    device.properties.contains_key(p)
                } else if let Some(rest) = w.binding.strip_prefix("alarm.") {
                    rest.strip_suffix(".active")
                        .map(|a| device.alarms.contains_key(a))
                        .unwrap_or(false)
                } else {
                    false
                };
                if !ok {
                    r.error(format!("{path}: invalid binding '{}'", w.binding));
                }
            }
            if !w.action.is_empty() {
                if let Some(cmd) = w.action.strip_prefix("command.") {
                    if !device.commands.contains_key(cmd) {
                        r.error(format!("{path}: unknown action command '{cmd}'"));
                    }
                } else {
                    r.error(format!("{path}: action must start with 'command.'"));
                }
            }
            if w.kind == "button" && w.action.is_empty() {
                r.warn(format!("{path}: button has no action"));
            }
        }
    }
    r
}

pub fn validate_project(
    manifest: &ProjectManifest,
    device: &DeviceModel,
    logic: &LogicModel,
    scene: &SceneModel,
) -> ValidationReport {
    let mut r = validate_manifest(manifest);
    r.merge(validate_device(device));
    r.merge(validate_logic(logic, device));
    r.merge(validate_scene(scene, device, logic));
    if manifest.target.trim().is_empty() {
        r.error("project.target must not be empty");
    }
    r
}
