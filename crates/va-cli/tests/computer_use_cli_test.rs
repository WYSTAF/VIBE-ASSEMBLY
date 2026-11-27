//! Integration tests for `vibe-assembly computer-use` (binary surface).
//! The dry-run driver never touches the OS, so these are safe anywhere.

use std::process::Command;

fn run_cli(args: &[&str]) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_vibe-assembly"))
        .args(args)
        .output()
        .expect("run vibe-assembly");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
    )
}

fn write_plan(tag: &str, plan: serde_json::Value) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("va-cu-plan-{tag}-{}.json", std::process::id()));
    std::fs::write(&path, plan.to_string()).unwrap();
    path
}

fn target() -> serde_json::Value {
    serde_json::json!({
        "app_name": "TestApp", "window_title": "Doc",
        "domain": null, "field_hint": null, "is_password_or_payment": false
    })
}

#[test]
fn computer_use_policy_json_shows_strict_defaults() {
    let (ok, stdout) = run_cli(&["computer-use", "policy", "--json"]);
    assert!(ok);
    let value: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(value["default_mode"], "ask_every_time");
    assert_eq!(value["allowed_apps"], serde_json::json!([]));
    assert_eq!(value["max_steps"], 50);
}

#[test]
fn computer_use_dry_run_readonly_allowed() {
    let plan = write_plan(
        "readonly",
        serde_json::json!({
            "target": target(),
            "policy": { "allowed_apps": ["TestApp"] },
            "actions": [
                { "type": "screenshot" },
                { "type": "move", "x": 10, "y": 10 },
                { "type": "wait", "ms": 5 }
            ]
        }),
    );
    let (ok, stdout) = run_cli(&["computer-use", "dry-run", plan.to_str().unwrap(), "--json"]);
    assert!(ok, "stdout: {stdout}");
    let value: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(value["verdict"], "allowed");
    assert_eq!(value["executed"], 3);
    let _ = std::fs::remove_file(plan);
}

#[test]
fn computer_use_dry_run_mutating_needs_approval() {
    let plan = write_plan(
        "mutating",
        serde_json::json!({
            "target": target(),
            "policy": { "allowed_apps": ["TestApp"] },
            "actions": [
                { "type": "click", "button": "left", "x": 10, "y": 10 }
            ]
        }),
    );
    let (ok, stdout) = run_cli(&["computer-use", "dry-run", plan.to_str().unwrap(), "--json"]);
    assert!(ok, "stdout: {stdout}");
    let value: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(value["verdict"], "needs_approval");
    assert_eq!(value["executed"], 0);
    let _ = std::fs::remove_file(plan);
}

#[test]
fn computer_use_dry_run_sensitive_takeover() {
    let mut t = target();
    t["field_hint"] = serde_json::json!("Password");
    let plan = write_plan(
        "sensitive",
        serde_json::json!({
            "target": t,
            "policy": { "allowed_apps": ["TestApp"] },
            "actions": [{ "type": "screenshot" }]
        }),
    );
    let (ok, stdout) = run_cli(&["computer-use", "dry-run", plan.to_str().unwrap(), "--json"]);
    assert!(ok, "stdout: {stdout}");
    let value: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(value["verdict"], "takeover_required");
    assert_eq!(value["executed"], 0);
    let _ = std::fs::remove_file(plan);
}

#[test]
fn computer_use_dry_run_bare_array_denied_for_unknown_app() {
    // Bare-array plans target the default "unknown" app, which the default
    // policy denies (fail-closed) — exit code must be non-zero.
    let plan = write_plan("bare", serde_json::json!([{ "type": "screenshot" }]));
    let (ok, stdout) = run_cli(&["computer-use", "dry-run", plan.to_str().unwrap(), "--json"]);
    assert!(!ok, "denied plans must fail: {stdout}");
    let value: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(value["verdict"], "denied");
    let _ = std::fs::remove_file(plan);
}
