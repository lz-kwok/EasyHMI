use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=EASYHMI_SYSROOT");
    println!("cargo:rerun-if-env-changed=EASYHMI_IR_PATH");
    println!("cargo:rerun-if-env-changed=EASYHMI_PROJECT_DIR");

    let sysroot = env::var("EASYHMI_SYSROOT").unwrap_or_else(|_| {
        "/opt/arm-buildroot-linux-gnueabihf_sdk-buildroot/arm-buildroot-linux-gnueabihf/sysroot"
            .to_string()
    });
    println!("cargo:rustc-link-search=native={sysroot}/usr/lib");
    println!("cargo:rustc-link-arg=-ldrm");
    println!("cargo:rustc-link-lib=static=z");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let default_project = manifest_dir.join("../../examples/pump_rtu");
    let project_dir = env::var("EASYHMI_PROJECT_DIR")
        .map(PathBuf::from)
        .unwrap_or(default_project);
    let ir_path = env::var("EASYHMI_IR_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| project_dir.join("generated/ir.json"));
    println!("cargo:rerun-if-changed={}", ir_path.display());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let out_ir = out_dir.join("embedded_ir.json");
    fs::copy(&ir_path, &out_ir).unwrap_or_else(|e| {
        panic!(
            "failed to embed IR from {} to {}: {e}",
            ir_path.display(),
            out_ir.display()
        )
    });
}
