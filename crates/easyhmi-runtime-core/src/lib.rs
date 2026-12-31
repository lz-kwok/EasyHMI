//! Platform-independent EasyHMI deterministic runtime core.
//!
//! This crate contains only device state, command handling, state machine,
//! alarm evaluation and deterministic time/event processing. It does not depend
//! on LVGL, Linux, input devices or rendering. The same core is used by the PC
//! simulator and can be embedded in a device runtime.

use device_model::{Action, AlarmDef, Condition, CommandDef, DeviceModel, LogicModel, Transition};
use easyhmi_ir::IrProject;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeEvent {
    pub at_ms: u64,
    pub kind: String,
    pub name: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AlarmState {
    pub condition_true: bool,
    pub latched: bool,
    pub acknowledged: bool,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandOutcome {
    pub accepted: bool,
    pub command: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RuntimeSnapshot {
    pub now_ms: u64,
    pub state: String,
    pub properties: BTreeMap<String, Value>,
    pub alarms: BTreeMap<String, AlarmState>,
    pub events: Vec<RuntimeEvent>,
}

#[derive(Debug, Clone)]
struct PendingCommand {
    name: String,
    deadline_ms: u64,
}

#[derive(Debug, Clone)]
pub struct Runtime {
    device: DeviceModel,
    logic: LogicModel,
    now_ms: u64,
    state: String,
    state_entered_ms: u64,
    properties: BTreeMap<String, Value>,
    alarms: BTreeMap<String, AlarmState>,
    events: Vec<RuntimeEvent>,
    queue: VecDeque<String>,
    pending_command: Option<PendingCommand>,
}

impl Runtime {
    pub fn new(ir: &IrProject) -> Self {
        let mut properties = BTreeMap::new();
        for (name, def) in &ir.device.properties {
            properties.insert(name.clone(), def.initial.clone());
        }
        let mut alarms = BTreeMap::new();
        for name in ir.device.alarms.keys() {
            alarms.insert(name.clone(), AlarmState::default());
        }
        let initial_state = ir.logic.initial_state.clone();
        let mut rt = Self {
            device: ir.device.clone(),
            logic: ir.logic.clone(),
            now_ms: 0,
            state: initial_state.clone(),
            state_entered_ms: 0,
            properties,
            alarms,
            events: Vec::new(),
            queue: VecDeque::new(),
            pending_command: None,
        };
        rt.log("state", &initial_state.clone(), "initial");
        rt.settle();
        rt
    }

    pub fn now_ms(&self) -> u64 {
        self.now_ms
    }

    pub fn state(&self) -> &str {
        &self.state
    }

    pub fn property(&self, name: &str) -> Option<&Value> {
        self.properties.get(name)
    }

    pub fn alarm(&self, name: &str) -> Option<&AlarmState> {
        self.alarms.get(name)
    }

    pub fn active_alarms(&self) -> Vec<String> {
        self.alarms
            .iter()
            .filter(|(_, a)| a.active)
            .map(|(k, _)| k.clone())
            .collect()
    }

    pub fn events(&self) -> &[RuntimeEvent] {
        &self.events
    }

    pub fn snapshot(&self) -> RuntimeSnapshot {
        RuntimeSnapshot {
            now_ms: self.now_ms,
            state: self.state.clone(),
            properties: self.properties.clone(),
            alarms: self.alarms.clone(),
            events: self.events.clone(),
        }
    }

    pub fn command_def(&self, name: &str) -> Option<&CommandDef> {
        self.device.commands.get(name)
    }

    pub fn device(&self) -> &DeviceModel {
        &self.device
    }

    fn log(&mut self, kind: &str, name: &str, detail: impl Into<String>) {
        self.events.push(RuntimeEvent {
            at_ms: self.now_ms,
            kind: kind.to_string(),
            name: name.to_string(),
            detail: detail.into(),
        });
    }

    fn set_property_raw(&mut self, name: &str, value: Value) -> bool {
        let Some(def) = self.device.properties.get(name).cloned() else {
            return false;
        };
        if let Some(range) = &def.range {
            if let Some(n) = value.as_f64() {
                if n < range.min || n > range.max {
                    self.log("property_rejected", name, format!("value {n} out of range"));
                    return false;
                }
            }
        }
        let old = self.properties.get(name).cloned();
        if old.as_ref() == Some(&value) {
            return false;
        }
        self.properties.insert(name.to_string(), value.clone());
        self.log("property", name, format!("{old:?} -> {value:?}"));
        true
    }

    /// Update a device property and process resulting events/alarms.
    pub fn set_property(&mut self, name: &str, value: Value) -> bool {
        if !self.properties.contains_key(name) {
            return false;
        }
        let changed = self.set_property_raw(name, value);
        if changed {
            self.queue.push_back(format!("property.{name}"));
            self.settle();
        }
        changed
    }

    /// Advance simulated time and fire due timer transitions deterministically.
    pub fn advance_to(&mut self, target_ms: u64) -> Result<(), String> {
        if target_ms < self.now_ms {
            return Err(format!(
                "cannot go backwards in time: {} -> {}",
                self.now_ms, target_ms
            ));
        }
        let mut guard = 0;
        loop {
            guard += 1;
            if guard > 128 {
                return Err("timer transition loop detected".to_string());
            }
            let mut best: Option<(u64, usize)> = None;
            for (idx, t) in self.logic.transitions.iter().enumerate() {
                if t.on != "timer" || !t.from.contains(&self.state) {
                    continue;
                }
                let Some(after) = t.after_ms else { continue };
                let due = self.state_entered_ms.saturating_add(after);
                if due > target_ms {
                    continue;
                }
                if let Some(c) = &t.condition {
                    if !self.eval_condition(c) {
                        continue;
                    }
                }
                let due = due.max(self.now_ms);
                if best.map(|(d, _)| due < d).unwrap_or(true) {
                    best = Some((due, idx));
                }
            }
            let timer_due = best.map(|(due, _)| due);
            let timeout_due = self
                .pending_command
                .as_ref()
                .map(|pending| pending.deadline_ms)
                .filter(|deadline| *deadline <= target_ms);
            // A timer due at the same instant completes the command before the deadline.
            let timeout_first = match (timeout_due, timer_due) {
                (Some(deadline), Some(tdue)) => deadline < tdue,
                (Some(_), None) => true,
                _ => false,
            };
            if timeout_first {
                let deadline = timeout_due.unwrap_or(self.now_ms);
                if let Some(pending) = self.pending_command.take() {
                    self.now_ms = deadline;
                    self.log(
                        "command_timeout",
                        &pending.name,
                        format!("deadline {}ms exceeded", deadline),
                    );
                    self.queue
                        .push_back(format!("command.{}.timeout", pending.name));
                    self.settle();
                }
                if let Some((due, idx)) = best {
                    if due <= self.now_ms {
                        self.apply_transition(&self.logic.transitions[idx].clone());
                        self.settle();
                    }
                }
            } else if let Some((due, idx)) = best {
                self.now_ms = due;
                self.apply_transition(&self.logic.transitions[idx].clone());
                self.settle();
            } else {
                break;
            }
        }
        self.now_ms = target_ms;
        Ok(())
    }

    pub fn execute_command(&mut self, name: &str) -> CommandOutcome {
        self.execute_command_with_args(name, &BTreeMap::new())
    }

    pub fn execute_command_with_args(
        &mut self,
        name: &str,
        _args: &BTreeMap<String, Value>,
    ) -> CommandOutcome {
        let Some(cmd) = self.device.commands.get(name).cloned() else {
            return self.reject(name, "unknown command");
        };
        for (i, pre) in cmd.preconditions.iter().enumerate() {
            if !self.eval_condition(pre) {
                let outcome = self.reject(name, format!("precondition {i} failed"));
                return outcome;
            }
        }
        if name == "acknowledge_alarm" {
            for (alarm_name, def) in &self.device.alarms {
                if def.latched {
                    if let Some(st) = self.alarms.get_mut(alarm_name) {
                        st.acknowledged = true;
                    }
                }
            }
            self.log("command", name, "accepted (acknowledge_alarm)");
            self.queue.push_back("alarms.acknowledged".to_string());
            self.settle();
            return CommandOutcome {
                accepted: true,
                command: name.to_string(),
                reason: "accepted".to_string(),
            };
        }
        let event = format!("command.{name}");
        if !self.has_matching_transition(&event) {
            return self.reject(name, "no matching transition");
        }
        let before_state = self.state.clone();
        self.log("command", name, "accepted");
        self.queue.push_back(event);
        self.settle();
        if let Some(timeout_ms) = cmd.timeout_ms {
            if self.state != before_state && self.has_timer_from_current() {
                self.pending_command = Some(PendingCommand {
                    name: name.to_string(),
                    deadline_ms: self.now_ms.saturating_add(timeout_ms),
                });
            }
        }
        CommandOutcome {
            accepted: true,
            command: name.to_string(),
            reason: "accepted".to_string(),
        }
    }

    pub fn send_event(&mut self, name: &str) {
        self.queue.push_back(name.to_string());
        self.settle();
    }

    fn reject(&mut self, name: &str, reason: impl Into<String>) -> CommandOutcome {
        let reason = reason.into();
        self.log("command_rejected", name, reason.clone());
        CommandOutcome {
            accepted: false,
            command: name.to_string(),
            reason,
        }
    }

    fn has_timer_from_current(&self) -> bool {
        self.logic
            .transitions
            .iter()
            .any(|t| t.on == "timer" && t.from.contains(&self.state))
    }

    fn has_matching_transition(&self, event: &str) -> bool {
        self.logic.transitions.iter().any(|t| {
            t.on == event
                && t.from.contains(&self.state)
                && t.condition.as_ref().map(|c| self.eval_condition(c)).unwrap_or(true)
        })
    }

    fn find_transition(&self, event: &str) -> Option<Transition> {
        self.logic
            .transitions
            .iter()
            .find(|t| {
                t.on == event
                    && t.from.contains(&self.state)
                    && t.condition.as_ref().map(|c| self.eval_condition(c)).unwrap_or(true)
            })
            .cloned()
    }

    fn process_event(&mut self, event: &str) -> bool {
        let Some(t) = self.find_transition(event) else {
            return false;
        };
        self.apply_transition(&t);
        true
    }

    fn apply_transition(&mut self, t: &Transition) {
        // Any transition after the initiating command completes or cancels its timeout.
        self.pending_command = None;
        let old = self.state.clone();
        self.state = t.to.clone();
        self.state_entered_ms = self.now_ms;
        self.log("transition", &t.id, format!("{old} -> {} via {}", t.to, t.on));
        for action in &t.actions {
            match action {
                Action::SetProperty { property, value } => {
                    if self.set_property_raw(property, value.clone()) {
                        self.queue.push_back(format!("property.{property}"));
                    }
                }
                Action::EmitEvent { name } => {
                    self.queue.push_back(name.clone());
                }
            }
        }
    }

    fn settle(&mut self) {
        let mut guard = 0;
        loop {
            guard += 1;
            if guard > 128 {
                self.log("runtime_error", "settle", "event loop guard exceeded");
                break;
            }
            let mut changed = false;
            while let Some(ev) = self.queue.pop_front() {
                if self.process_event(&ev) {
                    changed = true;
                }
            }
            let alarm_events = self.refresh_alarms();
            if !alarm_events.is_empty() {
                changed = true;
                for ev in alarm_events {
                    self.queue.push_back(ev);
                }
            }
            if !changed && self.queue.is_empty() {
                break;
            }
        }
    }

    fn refresh_alarms(&mut self) -> Vec<String> {
        let defs: Vec<(String, AlarmDef)> = self
            .device
            .alarms
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut events = Vec::new();
        for (name, def) in defs {
            let raw = self.eval_condition(&def.condition);
            let prev = self.alarms.get(&name).cloned().unwrap_or_default();
            let mut next = prev.clone();
            next.condition_true = raw;
            if raw && !prev.condition_true {
                if def.latched {
                    next.latched = true;
                    next.acknowledged = false;
                }
            }
            let effective = if def.latched {
                raw || (next.latched && !next.acknowledged)
            } else {
                raw
            };
            next.active = effective;
            if effective && !prev.active {
                self.log("alarm_active", &name, format!("{} {}", def.code, def.severity));
                events.push(format!("alarm.{name}"));
            } else if !effective && prev.active {
                self.log("alarm_clear", &name, def.code.clone());
                if !def.latched {
                    next.latched = false;
                    next.acknowledged = false;
                }
            }
            self.alarms.insert(name, next);
        }
        events
    }

    fn eval_condition(&self, cond: &Condition) -> bool {
        if let Some(items) = &cond.all {
            return items.iter().all(|c| self.eval_condition(c));
        }
        if let Some(items) = &cond.any {
            return items.iter().any(|c| self.eval_condition(c));
        }
        if let Some(inner) = &cond.not {
            return !self.eval_condition(inner);
        }
        if cond.no_active_alarms == Some(true) {
            return self.alarms.values().all(|a| !a.active);
        }
        if let Some(state) = &cond.state {
            return self.state == *state;
        }
        if let Some(alarm) = &cond.alarm {
            let active = self.alarms.get(alarm).map(|a| a.active).unwrap_or(false);
            return cond.active.unwrap_or(true) == active;
        }
        if let Some(prop) = &cond.property {
            let Some(value) = self.properties.get(prop) else {
                return false;
            };
            let Some(rhs) = &cond.value else { return false };
            let op = cond.op.as_deref().unwrap_or("==");
            return match op {
                "==" => values_equal(value, rhs),
                "!=" => !values_equal(value, rhs),
                ">" | ">=" | "<" | "<=" => {
                    let (Some(a), Some(b)) = (value.as_f64(), rhs.as_f64()) else {
                        return false;
                    };
                    match op {
                        ">" => a > b,
                        ">=" => a >= b,
                        "<" => a < b,
                        "<=" => a <= b,
                        _ => false,
                    }
                }
                _ => false,
            };
        }
        // Empty condition is rejected by the schema; treat as false at runtime.
        false
    }
}

fn values_equal(a: &Value, b: &Value) -> bool {
    if let (Some(x), Some(y)) = (a.as_f64(), b.as_f64()) {
        return x == y;
    }
    a == b
}
