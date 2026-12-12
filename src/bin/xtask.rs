//! Thin orchestration only: reuse the existing scripts and acceptance suites.
use std::{
    path::PathBuf,
    process::{Command, ExitCode},
};
fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new(program)
        .args(args)
        .status()
        .map_err(|e| format!("{program}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program}: {status}"))
    }
}
fn main() -> ExitCode {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if let Err(e) = std::env::set_current_dir(root) {
        eprintln!("xtask: {e}");
        return ExitCode::FAILURE;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() > 1 {
        eprintln!("Use cargo xtask help");
        return ExitCode::FAILURE;
    }
    let result = match args.first().map(String::as_str) {
        Some("build") => run("bash", &["boot/build.sh"]),
        Some("run") => Command::new("bash")
            .arg("boot/run.sh")
            .env("MBOS_SECURE", "1")
            .env("MBOS_WEB", "0")
            .status()
            .map_err(|e| e.to_string())
            .and_then(|s| {
                if s.success() {
                    Ok(())
                } else {
                    Err(s.to_string())
                }
            }),
        Some("check") => run("cargo", &["test", "--locked", "--all-targets"]).and_then(|()| {
            run(
                "cargo",
                &[
                    "clippy",
                    "--locked",
                    "--all-targets",
                    "--",
                    "-D",
                    "warnings",
                ],
            )
        }),
        Some("boot-test") => run("python3", &["boot/smoke.py"])
            .and_then(|()| run("python3", &["boot/web_smoke.py"]))
            .and_then(|()| run("python3", &["boot/secure_smoke.py"])),
        None | Some("help" | "--help") => {
            println!("MBOS tasks: build | run (secure, offline) | check | boot-test\nBuild prerequisites and full acceptance: docs/USAGE.md");
            Ok(())
        }
        _ => Err("Unknown task; use cargo xtask help".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xtask: {e}");
            ExitCode::FAILURE
        }
    }
}
