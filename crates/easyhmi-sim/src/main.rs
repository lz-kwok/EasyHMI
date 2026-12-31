use easyhmi_compiler::compile_project_dir;
use easyhmi_sim::record::{record_scenario, replay_recording, run_report, Recording};
use easyhmi_sim::{run_replay_test, run_scenario, Scenario};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn usage() {
    eprintln!(
        "Usage:\n  easyhmi-sim --project <dir> --scenario <scenario.json> [--replay] [--report]\n  easyhmi-sim --project <dir> --scenario <scenario.json> --record <recording.json>\n  easyhmi-sim --project <dir> --replay-recording <recording.json>"
    );
}

fn load_json<T: for<'de> serde::Deserialize<'de>>(path: &Path, label: &str) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {label}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("invalid {label} JSON: {e}"))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut project: Option<PathBuf> = None;
    let mut scenario_path: Option<PathBuf> = None;
    let mut recording_out: Option<PathBuf> = None;
    let mut replay_recording_path: Option<PathBuf> = None;
    let mut replay = false;
    let mut report = false;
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
            "--record" => {
                i += 1;
                if i >= args.len() {
                    usage();
                    return ExitCode::from(2);
                }
                recording_out = Some(PathBuf::from(&args[i]));
            }
            "--replay-recording" => {
                i += 1;
                if i >= args.len() {
                    usage();
                    return ExitCode::from(2);
                }
                replay_recording_path = Some(PathBuf::from(&args[i]));
            }
            "--replay" => replay = true,
            "--report" => report = true,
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
    let Some(project) = project else {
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
    if let Some(recording_path) = replay_recording_path {
        let recording: Recording = match load_json(&recording_path, "recording") {
            Ok(v) => v,
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(1);
            }
        };
        let diff = replay_recording(&ir, &recording);
        let ok = diff.ok;
        println!("{}", serde_json::to_string_pretty(&diff).unwrap_or_default());
        return if ok { ExitCode::SUCCESS } else { ExitCode::from(1) };
    }
    let Some(scenario_path) = scenario_path else {
        usage();
        return ExitCode::from(2);
    };
    let scenario: Scenario = match load_json(&scenario_path, "scenario") {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    if let Some(out_path) = recording_out {
        let project_id = ir.project.id.clone();
        let recording = record_scenario(&ir, &project_id, &scenario, 0);
        if let Some(parent) = out_path.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                eprintln!("cannot create {}: {e}", parent.display());
                return ExitCode::from(1);
            }
        }
        let text = match serde_json::to_string_pretty(&recording) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("cannot serialize recording: {e}");
                return ExitCode::from(1);
            }
        };
        if let Err(e) = std::fs::write(&out_path, text + "\n") {
            eprintln!("cannot write {}: {e}", out_path.display());
            return ExitCode::from(1);
        }
        let ok = recording.expected.ok;
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "ok": ok,
                "recorded": true,
                "scenario_id": scenario.id,
                "steps_run": recording.expected.steps_run,
                "out": out_path.display().to_string(),
            }))
            .unwrap_or_default()
        );
        return if ok { ExitCode::SUCCESS } else { ExitCode::from(1) };
    }
    if report {
        let sim_report = run_report(&ir, &scenario);
        let ok = sim_report.ok;
        println!(
            "{}",
            serde_json::to_string_pretty(&sim_report).unwrap_or_default()
        );
        return if ok { ExitCode::SUCCESS } else { ExitCode::from(1) };
    }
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
