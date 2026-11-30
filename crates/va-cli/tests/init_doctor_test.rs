//! Integration test: a fresh `init` workspace must pass `doctor`.
//! Regression guard for the init/doctor mismatch where the bare init
//! path never seeded `.ai/ticket_contract.md` or `.ai/project_config.md`
//! even though doctor hard-requires both.

use std::path::Path;
use std::process::Command;

fn run_cli(cwd: &Path, args: &[&str]) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_vibe-assembly"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run vibe-assembly");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
    )
}

#[test]
fn fresh_init_passes_doctor() {
    let base = std::env::temp_dir().join(format!("va-init-doctor-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();

    let (ok, stdout) = run_cli(&base, &["init", "demo"]);
    assert!(ok, "init failed: {stdout}");

    // The two files whose absence failed doctor on the shipped binary.
    let ai = base.join("demo").join(".ai");
    assert!(ai.join("ticket_contract.md").is_file());
    assert!(ai.join("project_config.md").is_file());

    let (ok, stdout) = run_cli(&base, &["--root", "demo", "doctor"]);
    assert!(ok, "doctor must pass on a fresh init: {stdout}");
    assert!(
        stdout.contains(".ai/ticket_contract.md present"),
        "doctor output: {stdout}"
    );
    assert!(
        stdout.contains("project configured"),
        "doctor output: {stdout}"
    );
    assert!(!stdout.contains('✘'), "doctor output: {stdout}");
    assert!(
        stdout.contains("All checks passed"),
        "doctor output: {stdout}"
    );

    let _ = std::fs::remove_dir_all(&base);
}
