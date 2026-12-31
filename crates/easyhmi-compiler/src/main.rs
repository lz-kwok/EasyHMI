use easyhmi_compiler::{compile_project_dir, validate_project_dir, write_ir};
use std::path::PathBuf;
use std::process::ExitCode;

fn usage() {
    eprintln!("Usage:\n  easyhmi-compiler validate --project <dir>\n  easyhmi-compiler compile --project <dir> [--out <ir.json>]");
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
        return ExitCode::from(2);
    }
    let cmd = args[0].as_str();
    let mut project: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--project" => {
                i += 1;
                if i >= args.len() {
                    usage();
                    return ExitCode::from(2);
                }
                project = Some(PathBuf::from(&args[i]));
            }
            "--out" => {
                i += 1;
                if i >= args.len() {
                    usage();
                    return ExitCode::from(2);
                }
                out = Some(PathBuf::from(&args[i]));
            }
            "--help" | "-h" => {
                usage();
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("unknown argument: {other}");
                usage();
                return ExitCode::from(2);
            }
        }
        i += 1;
    }
    let Some(project) = project else {
        usage();
        return ExitCode::from(2);
    };
    match cmd {
        "validate" => {
            let value = validate_project_dir(&project);
            println!("{}", serde_json::to_string_pretty(&value).unwrap_or_default());
            if value.get("valid").and_then(|v| v.as_bool()).unwrap_or(false) {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        "compile" => {
            let result = compile_project_dir(&project);
            let report = serde_json::to_string_pretty(&serde_json::json!({
                "ok": result.report.valid,
                "valid": result.report.valid,
                "errors": result.report.errors,
                "warnings": result.report.warnings,
            }))
            .unwrap_or_default();
            let Some(ir) = result.ir else {
                println!("{report}");
                return ExitCode::from(1);
            };
            if let Some(out) = out {
                if let Err(e) = write_ir(&ir, &out) {
                    eprintln!("{e}");
                    return ExitCode::from(1);
                }
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "ok": true,
                        "valid": true,
                        "project": ir.project.id,
                        "out": out.display().to_string(),
                        "warnings": result.report.warnings,
                    }))
                    .unwrap_or_default()
                );
            } else {
                println!("{}", ir.to_json_pretty().unwrap_or_default());
            }
            ExitCode::SUCCESS
        }
        _ => {
            usage();
            ExitCode::from(2)
        }
    }
}
