//! EasyHMI project validator and compiler: Device + Logic + Scene -> IR.

use device_model::{validate_project, ValidationReport};
use easyhmi_ir::{IrProject, IrProjectMeta, IR_SCHEMA_VERSION, IR_VERSION};
use serde_json::json;
use std::fs;
use std::path::Path;

#[derive(Debug)]
pub struct CompileOutput {
    pub ir: Option<IrProject>,
    pub report: ValidationReport,
}

pub fn compile_project_dir(dir: &Path) -> CompileOutput {
    let (manifest, device, logic, scene) = match device_model::load_project(dir) {
        Ok(v) => v,
        Err(errors) => {
            let mut report = ValidationReport::new();
            report.valid = false;
            report.errors = errors;
            return CompileOutput { ir: None, report };
        }
    };
    let mut report = validate_project(&manifest, &device, &logic, &scene);
    let simulation = match device_model::load_simulation(dir, &manifest) {
        Ok(value) => value,
        Err(e) => {
            report.error(e);
            return CompileOutput { ir: None, report };
        }
    };
    if !report.valid {
        return CompileOutput { ir: None, report };
    }
    let ir = IrProject {
        schema_version: IR_SCHEMA_VERSION.to_string(),
        ir_version: IR_VERSION.to_string(),
        project: IrProjectMeta {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            target: manifest.target.clone(),
        },
        device,
        logic,
        ui: scene,
        resources: json!({}),
        platform_constraints: json!({
            "target": manifest.target,
            "viewport": {
                "width": 800,
                "height": 480
            }
        }),
        simulation,
    };
    CompileOutput { ir: Some(ir), report }
}

pub fn write_ir(ir: &IrProject, out: &Path) -> Result<(), String> {
    let text = ir
        .to_json_pretty()
        .map_err(|e| format!("failed to serialize IR: {e}"))?;
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    fs::write(out, text + "\n").map_err(|e| format!("cannot write {}: {e}", out.display()))
}

/// Validate one project directory and return a JSON-serializable summary.
pub fn validate_project_dir(dir: &Path) -> serde_json::Value {
    match device_model::load_project(dir) {
        Ok((manifest, device, logic, scene)) => {
            let mut report = validate_project(&manifest, &device, &logic, &scene);
            if let Err(e) = device_model::load_simulation(dir, &manifest) {
                report.error(e);
            }
            json!({
                "ok": report.valid,
                "valid": report.valid,
                "project": manifest.id,
                "device": device.id,
                "logic": logic.id,
                "scene": scene.id,
                "errors": report.errors,
                "warnings": report.warnings,
            })
        }
        Err(errors) => json!({
            "ok": false,
            "valid": false,
            "errors": errors,
            "warnings": [],
        }),
    }
}
