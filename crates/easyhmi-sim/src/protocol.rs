//! Deterministic protocol/IO simulation adapters (Modbus RTU, local DI/DO, sensors).
//!
//! These adapters translate simulated wire/IO data into Runtime property updates
//! and support deterministic fault injection. They do not touch real device files.

use easyhmi_ir::IrProject;
use easyhmi_runtime_core::Runtime;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModbusFault {
    Timeout,
    PacketLoss,
    CrcError,
    ConnectionRefused,
    Offline,
}

impl ModbusFault {
    pub fn as_str(self) -> &'static str {
        match self {
            ModbusFault::Timeout => "timeout",
            ModbusFault::PacketLoss => "packet_loss",
            ModbusFault::CrcError => "crc_error",
            ModbusFault::ConnectionRefused => "connection_refused",
            ModbusFault::Offline => "offline",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "timeout" => Some(ModbusFault::Timeout),
            "packet_loss" => Some(ModbusFault::PacketLoss),
            "crc_error" => Some(ModbusFault::CrcError),
            "connection_refused" => Some(ModbusFault::ConnectionRefused),
            "offline" => Some(ModbusFault::Offline),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModbusError {
    Fault(ModbusFault),
    UnknownAddress,
}

impl ModbusError {
    pub fn as_str(&self) -> &'static str {
        match self {
            ModbusError::Fault(fault) => fault.as_str(),
            ModbusError::UnknownAddress => "unknown_address",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModbusTrace {
    pub op: String,
    pub address: u16,
    pub property: Option<String>,
    pub result: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault: Option<String>,
}

#[derive(Debug, Clone)]
struct ModbusBinding {
    property: String,
    scale: f64,
}

#[derive(Debug, Clone)]
pub struct ModbusRtuSim {
    unit_id: u8,
    holding: BTreeMap<u16, ModbusBinding>,
    coils: BTreeMap<u16, String>,
    offline: bool,
    queued_faults: VecDeque<ModbusFault>,
    trace: Vec<ModbusTrace>,
}

impl ModbusRtuSim {
    pub fn from_ir(ir: &IrProject) -> Self {
        Self::from_ir_with_protocol(ir, "modbus", &["rs485", "modbus_rtu"])
    }

    pub fn from_ir_tcp(ir: &IrProject) -> Self {
        Self::from_ir_with_protocol(ir, "modbus_tcp", &["modbus_tcp"])
    }

    fn from_ir_with_protocol(ir: &IrProject, config_key: &str, transports: &[&str]) -> Self {
        let modbus_cfg = ir.simulation.get(config_key);
        let protocol_name = modbus_cfg
            .and_then(|c| c.get("protocol"))
            .and_then(|v| v.as_str());
        let protocol = protocol_name
            .and_then(|name| ir.device.protocols.get(name))
            .or_else(|| {
                ir.device
                    .protocols
                    .values()
                    .find(|p| transports.contains(&p.transport.as_str()))
            });
        let default_unit = protocol
            .and_then(|p| p.config.get("unit_id"))
            .and_then(|v| v.as_u64())
            .unwrap_or(1) as u8;
        let unit_id = modbus_cfg
            .and_then(|c| c.get("unit_id"))
            .and_then(|v| v.as_u64())
            .unwrap_or(default_unit as u64) as u8;
        let mut holding = BTreeMap::new();
        let mut coils = BTreeMap::new();
        if let Some(protocol) = protocol {
            for binding in &protocol.bindings {
                let Some(table) = binding.get("table").and_then(|v| v.as_str()) else {
                    continue;
                };
                let Some(address) = binding.get("address").and_then(|v| v.as_u64()) else {
                    continue;
                };
                let Some(property) = binding.get("property").and_then(|v| v.as_str()) else {
                    continue;
                };
                let address = address as u16;
                match table {
                    "holding_register" => {
                        let scale = binding
                            .get("scale")
                            .and_then(|v| v.as_f64())
                            .unwrap_or(1.0);
                        holding.insert(
                            address,
                            ModbusBinding {
                                property: property.to_string(),
                                scale,
                            },
                        );
                    }
                    "coil" => {
                        coils.insert(address, property.to_string());
                    }
                    _ => {}
                }
            }
        }
        Self {
            unit_id,
            holding,
            coils,
            offline: false,
            queued_faults: VecDeque::new(),
            trace: Vec::new(),
        }
    }

    pub fn unit_id(&self) -> u8 {
        self.unit_id
    }

    pub fn is_offline(&self) -> bool {
        self.offline
    }

    pub fn trace(&self) -> &[ModbusTrace] {
        &self.trace
    }

    pub fn set_offline(&mut self, offline: bool) {
        self.offline = offline;
    }

    /// Queue a one-shot fault for the next Modbus transaction, or switch offline persistently.
    pub fn inject_fault(&mut self, fault: ModbusFault) {
        if fault == ModbusFault::Offline {
            self.offline = true;
        } else {
            self.queued_faults.push_back(fault);
        }
    }

    fn next_fault(&mut self) -> Option<ModbusFault> {
        if self.offline {
            Some(ModbusFault::Offline)
        } else {
            self.queued_faults.pop_front()
        }
    }

    pub fn write_holding(
        &mut self,
        runtime: &mut Runtime,
        address: u16,
        raw: u16,
    ) -> Result<bool, ModbusError> {
        let property = self.holding.get(&address).map(|b| b.property.clone());
        if let Some(fault) = self.next_fault() {
            self.record("write_holding", address, property, Err(fault));
            return Err(ModbusError::Fault(fault));
        }
        let Some(binding) = self.holding.get(&address).cloned() else {
            self.trace.push(ModbusTrace {
                op: "write_holding".to_string(),
                address,
                property: None,
                result: "error".to_string(),
                fault: Some("unknown_address".to_string()),
            });
            return Err(ModbusError::UnknownAddress);
        };
        let value = round6(raw as f64 * binding.scale);
        let changed = runtime.set_property(&binding.property, json!(value));
        self.trace.push(ModbusTrace {
            op: "write_holding".to_string(),
            address,
            property: Some(binding.property),
            result: "ok".to_string(),
            fault: None,
        });
        Ok(changed)
    }

    pub fn write_coil(
        &mut self,
        runtime: &mut Runtime,
        address: u16,
        value: bool,
    ) -> Result<bool, ModbusError> {
        let property = self.coils.get(&address).cloned();
        if let Some(fault) = self.next_fault() {
            self.record("write_coil", address, property, Err(fault));
            return Err(ModbusError::Fault(fault));
        }
        let Some(property) = property else {
            self.trace.push(ModbusTrace {
                op: "write_coil".to_string(),
                address,
                property: None,
                result: "error".to_string(),
                fault: Some("unknown_address".to_string()),
            });
            return Err(ModbusError::UnknownAddress);
        };
        let changed = runtime.set_property(&property, json!(value));
        self.trace.push(ModbusTrace {
            op: "write_coil".to_string(),
            address,
            property: Some(property),
            result: "ok".to_string(),
            fault: None,
        });
        Ok(changed)
    }

    pub fn read_holding(
        &mut self,
        runtime: &Runtime,
        address: u16,
    ) -> Result<u16, ModbusError> {
        let property = self.holding.get(&address).map(|b| b.property.clone());
        if let Some(fault) = self.next_fault() {
            self.record("read_holding", address, property, Err(fault));
            return Err(ModbusError::Fault(fault));
        }
        let Some(binding) = self.holding.get(&address).cloned() else {
            self.trace.push(ModbusTrace {
                op: "read_holding".to_string(),
                address,
                property: None,
                result: "error".to_string(),
                fault: Some("unknown_address".to_string()),
            });
            return Err(ModbusError::UnknownAddress);
        };
        let value = runtime
            .property(&binding.property)
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let raw = (value / binding.scale).round().clamp(0.0, 65535.0) as u16;
        self.trace.push(ModbusTrace {
            op: "read_holding".to_string(),
            address,
            property: Some(binding.property),
            result: "ok".to_string(),
            fault: None,
        });
        Ok(raw)
    }

    pub fn read_coil(&mut self, runtime: &Runtime, address: u16) -> Result<bool, ModbusError> {
        let property = self.coils.get(&address).cloned();
        if let Some(fault) = self.next_fault() {
            self.record("read_coil", address, property, Err(fault));
            return Err(ModbusError::Fault(fault));
        }
        let Some(property) = property else {
            self.trace.push(ModbusTrace {
                op: "read_coil".to_string(),
                address,
                property: None,
                result: "error".to_string(),
                fault: Some("unknown_address".to_string()),
            });
            return Err(ModbusError::UnknownAddress);
        };
        let value = runtime
            .property(&property)
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        self.trace.push(ModbusTrace {
            op: "read_coil".to_string(),
            address,
            property: Some(property),
            result: "ok".to_string(),
            fault: None,
        });
        Ok(value)
    }

    fn record(
        &mut self,
        op: &str,
        address: u16,
        property: Option<String>,
        result: Result<(), ModbusFault>,
    ) {
        match result {
            Ok(()) => self.trace.push(ModbusTrace {
                op: op.to_string(),
                address,
                property,
                result: "ok".to_string(),
                fault: None,
            }),
            Err(fault) => self.trace.push(ModbusTrace {
                op: op.to_string(),
                address,
                property,
                result: "fault".to_string(),
                fault: Some(fault.as_str().to_string()),
            }),
        }
    }
}

fn round6(value: f64) -> f64 {
    (value * 1_000_000.0).round() / 1_000_000.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IoChannel {
    pub channel: String,
    pub property: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IoConfig {
    #[serde(default)]
    pub di: Vec<IoChannel>,
    #[serde(default)]
    pub r#do: Vec<IoChannel>,
}

#[derive(Debug, Clone, Default)]
pub struct LocalIoSim {
    di: BTreeMap<String, String>,
    do_channels: BTreeMap<String, String>,
}

impl LocalIoSim {
    pub fn from_ir(ir: &IrProject) -> Self {
        let mut sim = Self::default();
        let Some(io) = ir.simulation.get("io") else {
            return sim;
        };
        if let Some(di) = io.get("di").and_then(|v| v.as_array()) {
            for item in di {
                if let (Some(ch), Some(prop)) = (
                    item.get("channel").and_then(|v| v.as_str()),
                    item.get("property").and_then(|v| v.as_str()),
                ) {
                    sim.di.insert(ch.to_string(), prop.to_string());
                }
            }
        }
        if let Some(dos) = io.get("do").and_then(|v| v.as_array()) {
            for item in dos {
                if let (Some(ch), Some(prop)) = (
                    item.get("channel").and_then(|v| v.as_str()),
                    item.get("property").and_then(|v| v.as_str()),
                ) {
                    sim.do_channels.insert(ch.to_string(), prop.to_string());
                }
            }
        }
        sim
    }

    pub fn set_di(
        &mut self,
        runtime: &mut Runtime,
        channel: &str,
        value: bool,
    ) -> Result<bool, String> {
        let property = self
            .di
            .get(channel)
            .cloned()
            .ok_or_else(|| format!("unknown DI channel '{channel}'"))?;
        Ok(runtime.set_property(&property, json!(value)))
    }

    pub fn read_di(&self, runtime: &Runtime, channel: &str) -> Result<bool, String> {
        let property = self
            .di
            .get(channel)
            .ok_or_else(|| format!("unknown DI channel '{channel}'"))?;
        runtime
            .property(property)
            .and_then(|v| v.as_bool())
            .ok_or_else(|| format!("DI channel '{channel}' property is not boolean"))
    }

    pub fn read_do(&self, runtime: &Runtime, channel: &str) -> Result<bool, String> {
        let property = self
            .do_channels
            .get(channel)
            .ok_or_else(|| format!("unknown DO channel '{channel}'"))?;
        runtime
            .property(property)
            .and_then(|v| v.as_bool())
            .ok_or_else(|| format!("DO channel '{channel}' property is not boolean"))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorNoiseConfig {
    pub noise_amplitude: f64,
    pub seed: u64,
}

#[derive(Debug, Clone, Default)]
pub struct SensorSim {
    configs: BTreeMap<String, SensorNoiseConfig>,
    states: BTreeMap<String, u64>,
}

impl SensorSim {
    pub fn from_ir(ir: &IrProject) -> Self {
        let mut sim = Self::default();
        if let Some(sensors) = ir.simulation.get("sensors").and_then(|v| v.as_object()) {
            for (name, cfg) in sensors {
                let amplitude = cfg
                    .get("noise_amplitude")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                let seed = cfg.get("seed").and_then(|v| v.as_u64()).unwrap_or(1);
                sim.configs.insert(
                    name.clone(),
                    SensorNoiseConfig {
                        noise_amplitude: amplitude,
                        seed,
                    },
                );
            }
        }
        sim
    }

    /// Apply deterministic band-limited noise to one numeric runtime property.
    pub fn sample(
        &mut self,
        runtime: &mut Runtime,
        property: &str,
        amplitude_override: Option<f64>,
        seed_override: Option<u64>,
    ) -> Result<f64, String> {
        let def = runtime
            .device()
            .properties
            .get(property)
            .cloned()
            .ok_or_else(|| format!("unknown sensor property '{property}'"))?;
        if def.kind != "number" && def.kind != "integer" {
            return Err(format!("sensor property '{property}' is not numeric"));
        }
        let cfg = self.configs.get(property).cloned();
        let amplitude = amplitude_override
            .or_else(|| cfg.as_ref().map(|c| c.noise_amplitude))
            .unwrap_or(0.01);
        let seed = seed_override
            .or_else(|| cfg.as_ref().map(|c| c.seed))
            .unwrap_or(1);
        let state = self.states.entry(property.to_string()).or_insert(seed);
        if seed_override.is_some() {
            *state = seed;
        }
        let unit = next_unit(state);
        let delta = (unit * 2.0 - 1.0) * amplitude;
        let current = runtime
            .property(property)
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let mut value = current + delta;
        if let Some(range) = &def.range {
            value = value.clamp(range.min, range.max);
        }
        let value = if def.kind == "integer" {
            value.round()
        } else {
            (value * 10_000.0).round() / 10_000.0
        };
        runtime.set_property(property, json!(value));
        Ok(value)
    }
}

/// Deterministic 64-bit LCG (no external RNG dependency).
fn next_unit(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    let bits = (*state >> 33) as u32;
    (bits as f64) / (u32::MAX as f64 + 1.0)
}

pub type ModbusTcpSim = ModbusRtuSim;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanTrace {
    pub frame_id: u32,
    pub property: Option<String>,
    pub result: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanError {
    BusOff,
    UnknownFrame,
    InvalidPayload,
}

impl CanError {
    pub fn as_str(&self) -> &'static str {
        match self {
            CanError::BusOff => "bus_off",
            CanError::UnknownFrame => "unknown_frame",
            CanError::InvalidPayload => "invalid_payload",
        }
    }
}

#[derive(Debug, Clone)]
struct CanBinding {
    property: String,
    bool_kind: bool,
    scale: f64,
    offset: f64,
}

#[derive(Debug, Clone)]
pub struct CanSim {
    bindings: BTreeMap<u32, CanBinding>,
    bus_off: bool,
    trace: Vec<CanTrace>,
}

impl CanSim {
    pub fn from_ir(ir: &IrProject) -> Self {
        let cfg = ir.simulation.get("can");
        let protocol_name = cfg.and_then(|c| c.get("protocol")).and_then(|v| v.as_str());
        let protocol = protocol_name
            .and_then(|name| ir.device.protocols.get(name))
            .or_else(|| ir.device.protocols.values().find(|p| p.transport == "can"));
        let mut bindings = BTreeMap::new();
        if let Some(protocol) = protocol {
            for binding in &protocol.bindings {
                let Some(frame_id) = binding.get("frame_id").and_then(|v| v.as_u64()) else {
                    continue;
                };
                let Some(property) = binding.get("property").and_then(|v| v.as_str()) else {
                    continue;
                };
                let scale = binding.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0);
                let offset = binding.get("offset").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let bool_kind = ir
                    .device
                    .properties
                    .get(property)
                    .map(|p| p.kind == "boolean")
                    .unwrap_or(false);
                bindings.insert(
                    frame_id as u32,
                    CanBinding {
                        property: property.to_string(),
                        bool_kind,
                        scale,
                        offset,
                    },
                );
            }
        }
        Self {
            bindings,
            bus_off: false,
            trace: Vec::new(),
        }
    }

    pub fn trace(&self) -> &[CanTrace] {
        &self.trace
    }

    pub fn set_bus_off(&mut self, off: bool) {
        self.bus_off = off;
    }

    pub fn send_frame(
        &mut self,
        runtime: &mut Runtime,
        frame_id: u32,
        value: &Value,
    ) -> Result<bool, CanError> {
        if self.bus_off {
            self.trace.push(CanTrace {
                frame_id,
                property: None,
                result: "bus_off".to_string(),
            });
            return Err(CanError::BusOff);
        }
        let Some(binding) = self.bindings.get(&frame_id).cloned() else {
            self.trace.push(CanTrace {
                frame_id,
                property: None,
                result: "unknown_frame".to_string(),
            });
            return Err(CanError::UnknownFrame);
        };
        let property_value = if binding.bool_kind {
            match value.as_bool() {
                Some(v) => json!(v),
                None => return Err(CanError::InvalidPayload),
            }
        } else {
            match value.as_f64() {
                Some(v) => json!(round6(v * binding.scale + binding.offset)),
                None => return Err(CanError::InvalidPayload),
            }
        };
        let changed = runtime.set_property(&binding.property, property_value);
        self.trace.push(CanTrace {
            frame_id,
            property: Some(binding.property),
            result: "ok".to_string(),
        });
        Ok(changed)
    }
}

#[derive(Debug, Clone)]
struct AdcBinding {
    property: String,
    min: f64,
    max: f64,
    max_counts: u64,
}

#[derive(Debug, Clone, Default)]
pub struct AdcSim {
    channels: BTreeMap<String, AdcBinding>,
}

impl AdcSim {
    pub fn from_ir(ir: &IrProject) -> Self {
        let mut sim = Self::default();
        let Some(items) = ir.simulation.get("adc").and_then(|v| v.as_array()) else {
            return sim;
        };
        for item in items {
            let (Some(channel), Some(property)) = (
                item.get("channel").and_then(|v| v.as_str()),
                item.get("property").and_then(|v| v.as_str()),
            ) else {
                continue;
            };
            let resolution = item.get("resolution").and_then(|v| v.as_u64()).unwrap_or(12);
            let max_counts = if resolution >= 64 { u64::MAX } else { (1u64 << resolution) - 1 };
            sim.channels.insert(
                channel.to_string(),
                AdcBinding {
                    property: property.to_string(),
                    min: item.get("min").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    max: item.get("max").and_then(|v| v.as_f64()).unwrap_or(1.0),
                    max_counts,
                },
            );
        }
        sim
    }

    pub fn write_raw(
        &mut self,
        runtime: &mut Runtime,
        channel: &str,
        raw: u64,
    ) -> Result<f64, String> {
        let binding = self
            .channels
            .get(channel)
            .cloned()
            .ok_or_else(|| format!("unknown ADC channel '{channel}'"))?;
        if raw > binding.max_counts {
            return Err(format!(
                "ADC raw {raw} out of range 0..{}",
                binding.max_counts
            ));
        }
        let value = binding.min
            + (raw as f64 / binding.max_counts as f64) * (binding.max - binding.min);
        let value = (value * 10_000.0).round() / 10_000.0;
        runtime.set_property(&binding.property, json!(value));
        Ok(value)
    }
}

#[derive(Debug, Clone)]
struct PwmBinding {
    property: String,
    min: f64,
    max: f64,
}

#[derive(Debug, Clone, Default)]
pub struct PwmSim {
    channels: BTreeMap<String, PwmBinding>,
}

impl PwmSim {
    pub fn from_ir(ir: &IrProject) -> Self {
        let mut sim = Self::default();
        let Some(items) = ir.simulation.get("pwm").and_then(|v| v.as_array()) else {
            return sim;
        };
        for item in items {
            let (Some(channel), Some(property)) = (
                item.get("channel").and_then(|v| v.as_str()),
                item.get("property").and_then(|v| v.as_str()),
            ) else {
                continue;
            };
            sim.channels.insert(
                channel.to_string(),
                PwmBinding {
                    property: property.to_string(),
                    min: item.get("min").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    max: item.get("max").and_then(|v| v.as_f64()).unwrap_or(100.0),
                },
            );
        }
        sim
    }

    pub fn duty_percent(&self, runtime: &Runtime, channel: &str) -> Result<f64, String> {
        let binding = self
            .channels
            .get(channel)
            .ok_or_else(|| format!("unknown PWM channel '{channel}'"))?;
        let value = runtime
            .property(&binding.property)
            .and_then(|v| v.as_f64())
            .ok_or_else(|| format!("PWM channel '{channel}' property is not numeric"))?;
        let span = binding.max - binding.min;
        let ratio = if span.abs() < f64::EPSILON {
            0.0
        } else {
            ((value - binding.min) / span).clamp(0.0, 1.0)
        };
        Ok(((ratio * 100.0) * 100.0).round() / 100.0)
    }
}

/// Helper to validate simulation config shape without a full JSON-schema dependency.
pub fn validate_simulation_config(value: &Value) -> Result<(), String> {
    if value.is_null() {
        return Ok(());
    }
    let Some(obj) = value.as_object() else {
        return Err("simulation config must be an object".to_string());
    };
    if obj.get("schema_version").and_then(|v| v.as_str()) != Some("1.0") {
        return Err("simulation.schema_version must be 1.0".to_string());
    }
    if let Some(io) = obj.get("io").and_then(|v| v.as_object()) {
        for key in ["di", "do"] {
            if let Some(items) = io.get(key).and_then(|v| v.as_array()) {
                for (i, item) in items.iter().enumerate() {
                    if item.get("channel").and_then(|v| v.as_str()).is_none()
                        || item.get("property").and_then(|v| v.as_str()).is_none()
                    {
                        return Err(format!("simulation.io.{key}[{i}] requires channel and property"));
                    }
                }
            }
        }
    }
    Ok(())
}
