//! Platform-independent EasyHMI IR v1.
//!
//! The IR is the stable contract between the compiler, simulator, AI tools and
//! runtime/renderer implementations. JSON schemas describe the serialized form;
//! these Rust types are used by host tools and runtimes.

use device_model::{DeviceModel, LogicModel, SceneModel};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const IR_SCHEMA_VERSION: &str = "1.0";
pub const IR_VERSION: &str = "1.0";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IrProjectMeta {
    pub id: String,
    pub name: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IrProject {
    pub schema_version: String,
    pub ir_version: String,
    pub project: IrProjectMeta,
    pub device: DeviceModel,
    pub logic: LogicModel,
    pub ui: SceneModel,
    #[serde(default)]
    pub resources: Value,
    #[serde(default)]
    pub platform_constraints: Value,
    /// Optional deterministic simulator configuration (IO mappings, sensor models, etc.).
    #[serde(default)]
    pub simulation: Value,
}

impl IrProject {
    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}
