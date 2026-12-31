use easyhmi_compiler::compile_project_dir;
use easyhmi_sim::{run_replay_test, run_scenario, Scenario};
use std::path::PathBuf;
use std::process::ExitCode;

fn usage() {
    eprintln!("Usage:\n  easyhmi-sim --project <dir> --scenario <scenario.json> [--replay]");
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut project: Option<PathBuf> = None;
    let mut scenario_path: Option<PathBuf> = None;
    let mut replay = false;
    let mut i = 0;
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
            "--scenario" => {
                i += 1;
                if i >= args.len() {
                    usage();
                    return ExitCode::from(2);
                }
                scenario_path = Some(PathBuf::from(&args[i]));
            }
            "--replay" => replay = true,
            "-h" | "--help" => {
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
    let (Some(project), Some(scenario_path)) = (project, scenario_path) else {
        usage();
        return ExitCode::from(2);
    };
    let compiled = compile_project_dir(&project);
    let Some(ir) = compiled.ir else {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "ok": false,
                "errors": compiled.report.errors,
                "warnings": compiled.report.warnings,
            }))
            .unwrap_or_default()
        );
        return ExitCode::from(1);
    };
    let scenario: Scenario = match std::fs::read_to_string(&scenario_path)
        .map_err(|e| format!("cannot read scenario: {e}"))
        .and_then(|s| serde_json::from_str(&s).map_err(|e| format!("invalid scenario JSON: {e}")))
    {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    if replay {
        let result = run_replay_test(&ir, &scenario);
        let ok = result.ok;
        println!("{}", serde_json::to_string_pretty(&result).unwrap_or_default());
        if ok { ExitCode::SUCCESS } else { ExitCode::from(1) }
    } else {
        let result = run_scenario(&ir, &scenario);
        let ok = result.ok;
        println!("{}", serde_json::to_string_pretty(&result).unwrap_or_default());
        if ok { ExitCode::SUCCESS } else { ExitCode::from(1) }
    }
}
