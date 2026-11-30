//! Project initialization, template application, and pristine state reset.
//! Native Rust implementation of `reset-template-state.js` and `bin/cli.js`.

use std::fs;
use std::path::Path;

use crate::lock::acquire_task_lock;

pub const DEFAULT_ACTIVE_TASK: &str = r#"# Active Task Assignment Blueprint

## Wave
- **Name:** First Feature
- **Objective:** Define and deliver the first feature of this project. Replace this blueprint with your real task via 👑 Boss Mode.
- **Status:** awaiting_boss
- **User paste:** n/a - Boss has not scoped any tickets yet.

## Status Snapshot
- **current_ticket:** none
- **completed_tickets:** none
- **remaining_tickets:** none
- **resume_rule:** Open the explicit Active Ticket, read its `relay_notes`, and continue at the first step without successful verification evidence.

## Active Ticket
- **id:** none

## Queue
| order | id | title | status | effort | depends_on |
|------:|----|-------|--------|--------|------------|

(No tickets yet. 👑 Boss fills this table per `.ai/ticket_contract.md`.)
"#;

pub const DEFAULT_CURRENT_STATE: &str = r#"# Current Operational State
- **Active Milestone:** Project Initialization
- **Current Assignment:** none - awaiting first Boss blueprint.
- **Planning Status:** No tickets defined yet.
- **Implementation Status:** Not started.
- **Verification Status:** Nothing to verify yet.
- **Resume Anchor:** n/a - no active tickets.
- **Blockers:** None.
"#;

pub const DEFAULT_PROGRESS: &str = r#"# Project Progress

## Active Wave
- (none yet - 👑 Boss records the first wave here)

## Scope Guard
- (👑 Boss narrows this when the first wave is scoped)

## Historical Waves
- (empty)
"#;

pub const DEFAULT_SESSION_CONTEXT: &str = r#"# ⏳ Active Session Context Handoff
Last Session Status: Fresh template - no sessions yet.
Active Blockers: None
Next Immediate Action Step: Switch to 💬 Chat to shape your idea, or 👑 Boss to scope the first feature.
"#;

pub const DEFAULT_KNOWN_BUGS: &str = r#"# 🐞 Forensic Anomaly Log
No active anomalies detected. Code and Debug modes can append records directly here.
"#;

pub const DEFAULT_CHANGELOG: &str = r#"# Changelog (agent OS)
- Template initialized.
"#;

pub const DEFAULT_VERIFICATION: &str = r#"# Verification Record & Proven Baselines
Current Feature Proven: Base AI Operating System Initialized
Test Suites & Checks Executed:
[x] Template initialized with native Rust tooling.

Runtime Environment Specs:
Engine Host: Standalone Rust Engine
Persistence: None

Last Date Proven Working: never - nothing executed yet.
"#;

pub const DEFAULT_TICKET_CONTRACT: &str = r#"# Ticket Contract

## Purpose

Chat brainstorms → Boss emits S-sized machine-checkable micro-tickets → weak/cheap Code models execute one ticket per session. **Disk is source of truth.** Chat history is never required for correctness. When a model hits rate-limit or context death mid-ticket, the next session resumes from disk `relay_notes` — no replay needed.

## Ticket Schema

| Field | Rules |
|-------|-------|
| `id` | `T-NNN` (e.g. T-001) |
| `title` | Imperative verb phrase; one outcome |
| `status` | `pending` \| `in_progress` \| `blocked` \| `done` \| `failed` |
| `order` | Integer execution order |
| `depends_on` | Ticket id(s) or `none` |
| `effort` | Prefer `S`; if M/L, Boss must split before handoff |
| `files_allowed` | Explicit path list — **hard allowlist**; Code may only edit these |
| `files_forbidden` | Optional; default = everything not in allowlist |
| `context_inline` | Facts + short excerpts; never "as discussed" |
| `steps` | 3–12 steps; each step ends with verification command + expected result |
| `done_when` | Machine-checkable (commands, exit codes, greps) |
| `stop_when` | Escalate to Boss/Debug; no improvisation outside allowlist |
| `relay_notes` | Starts empty; Code appends durable per-step verification evidence |

**Hard rules:**
- The Queue is the complete ordered work list; it does not select work for Code.
- `## Active Ticket` is the sole execution pointer and contains exactly one `- **id:** T-NNN` entry while work remains.
- The pointed Queue row and ticket Meta must exist exactly once, use the same status and dependencies, have status `pending` or `in_progress`, and have every dependency `done`.
- When all Queue rows are `done`, the Active Ticket id must be `none`; `none` is invalid while work remains.
- Missing, duplicate, stale, blocked, failed, or contradictory state fails closed. Code stops and returns to Boss; it never infers or falls back to another Queue ticket.
- **Completion Gate:** a ticket may be marked `done` ONLY after every step has an exit-code-0 relay entry AND the resulting file still passes these consistency rules (pointer ↔ Queue ↔ Meta agree). If marking done would create inconsistent state, fix the state first — a broken `done` is worse than an honest `in_progress`.
- One ticket ≈ one weak-model session budget.
- No ticket may require whole-repo recon; only allowlisted files + named commands.
- Everything not in `files_allowed` is off-limits for edits.

## `active_task.md` Canonical Layout

Every Boss blueprint for Code uses this skeleton:

```markdown
# 🎯 Active Task Assignment Blueprint

## Wave
- **Name:** …
- **Objective:** … (one paragraph)
- **Status:** planning_complete
- **User paste:** `Execute active task`

## Status Snapshot
- **current_ticket:** T-001
- **completed_tickets:** none
- **remaining_tickets:** T-001
- **resume_rule:** Open the explicit Active Ticket, read its `relay_notes`, and continue at the first step without successful verification evidence.

## Active Ticket
- **id:** T-001

## Queue
| order | id | title | status | effort | depends_on |
|------:|----|-------|--------|--------|------------|
| 1 | T-001 | … | pending | S | none |

## Ticket T-001
### Meta
- **status:** pending
- **effort:** S
- **depends_on:** none
- **files_allowed:**
  - path/one
- **files_forbidden:** (default: all other paths)

### context_inline
…

### Steps
1. …
   - **Verify:** `command` → expected …
2. …

### done_when
- …

### stop_when
- …

### relay_notes
- (empty until Code runs)
```

## Relay Protocol

1. **Source of truth:** `.ai/active_task.md` only (plus files listed in the Active Ticket's allowlist). Optional read of this file if schema is unclear is not a substitute for the ticket body.
2. **On Code session start:**
   - Read `## Active Ticket`; do not scan the Queue to choose a ticket.
   - Validate the pointer, Queue row, ticket Meta, status, and dependencies against the hard rules. On any conflict, stop and return to Boss without editing production files.
   - If its synchronized status is `pending`, change both Queue and Meta status to `in_progress` in one edit.
   - Read `relay_notes`; resume at the first step without successful verification evidence.
3. **After each completed step:** append an entry to `relay_notes` before starting the next step. Every entry contains the step number, changed paths, exact verification command, exit code, and next step. Only exit code 0 advances the resume point.
4. **On ticket completion:** in one edit, append final evidence, mark Queue and Meta status `done`, point `## Active Ticket` to the next dependency-ready `pending` ticket, and refresh every Status Snapshot field. If no work remains, use Active Ticket id `none`.
5. **On STOP / rate-limit / context pressure:** preserve synchronized status, append the latest evidence and exact next step, then tell the user to switch to Code and say `Continue relay`. Use `Execute active task` for a fresh pending Active Ticket.
6. **Never** depend on chat history for correctness.

## Sample Ticket (EXAMPLE ONLY — not for execution)

```
## Status Snapshot
- **current_ticket:** T-999
- **completed_tickets:** none
- **remaining_tickets:** T-999
- **resume_rule:** Open the explicit Active Ticket, read its `relay_notes`, and continue at the first step without successful verification evidence.

## Active Ticket
- **id:** T-999

## Queue
| order | id | title | status | effort | depends_on |
|------:|----|-------|--------|--------|------------|
| 1 | T-999 | Record the Current Relay | pending | S | none |

## Ticket T-999
### Meta
- **status:** pending
- **effort:** S
- **depends_on:** none
- **files_allowed:**
  - .ai/current_state.md
- **files_forbidden:** (default: all other paths)

### context_inline
current_state.md tracks the active milestone and blocked-on field.
The file uses YAML-like frontmatter with a "Blocked On:" line.

### Steps
1. Read `.ai/current_state.md` and find the "Blocked On:" line.
   - **Verify:** `findstr "Blocked On:" .ai\current_state.md` → non-empty output
2. Append a new line after "Blocked On:" that reads: "Relay: T-999 in progress".
   - **Verify:** `findstr "Relay:" .ai\current_state.md` → "Relay: T-999 in progress"
3. Update the Queue row for T-999 to status "done".
   - **Verify:** `findstr "T-999" .ai\active_task.md` → status "done"

### done_when
- `findstr "Relay:" .ai\current_state.md` exits 0
- Queue row for T-999 shows "done"

### stop_when
- current_state.md is not in files_allowed
- Need to modify any file outside .ai/current_state.md

### relay_notes
- (empty until Code runs)
```
"#;

pub const DEFAULT_PROJECT_CONFIG: &str = r#"# ⚙️ Static Project Configuration Metadata

## Stack Configuration
- Project Name: CHANGE_ME_PROJECT_NAME
- Primary Language: (not set yet — 👑 Boss records it when scoping the first feature)
- Core Framework: (none yet)
- Storage Engine: (none yet)
- Package Manager: (none yet)

## Environment Parameters
- Local Base URL: (none yet)
- Repository Host: (not set yet — 👑 Boss records it when the repo is published)
- Source Root: ./

> Note: this project was bootstrapped with the default Vibe Assembly template set.
> Fill in the remaining values when scoping your first feature with 👑 Boss.
"#;

pub const DEFAULT_PROJECT_OVERVIEW: &str = r#"# 📝 Project Overview
Core Vision: CHANGE_ME_PROJECT_NAME — (👑 Boss records the one-line vision when scoping the first feature)
Target Core Features:
- [ ] (first feature — 👑 Boss scopes it into .ai/active_task.md)
Strategic Non-Goals: (none recorded yet)
"#;

pub fn pristine_template_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("active_task.md", DEFAULT_ACTIVE_TASK),
        ("current_state.md", DEFAULT_CURRENT_STATE),
        ("progress.md", DEFAULT_PROGRESS),
        ("session_context.md", DEFAULT_SESSION_CONTEXT),
        ("known_bugs.md", DEFAULT_KNOWN_BUGS),
        ("changelog.md", DEFAULT_CHANGELOG),
        ("verification.md", DEFAULT_VERIFICATION),
    ]
}

/// Files `init_workspace` writes on top of the pristine set: durable
/// contract/configuration documents that Boss and Code read but that are
/// not volatile state. `reset_template_state` deliberately does NOT
/// rewrite these — reset restores volatile state only and must never
/// clobber durable, template-seeded files (project configuration above
/// all). A named template's own seeded copies, applied after these
/// defaults, win over them.
pub fn init_seed_files() -> Vec<(&'static str, &'static str)> {
    let mut files = pristine_template_files();
    files.push(("ticket_contract.md", DEFAULT_TICKET_CONTRACT));
    files.push(("project_config.md", DEFAULT_PROJECT_CONFIG));
    files.push(("project_overview.md", DEFAULT_PROJECT_OVERVIEW));
    files
}

/// Reset volatile .ai/ state to pristine template defaults while holding
/// the single-writer task lock to preserve ADR-007.
pub fn reset_template_state(project_dir: &Path) -> Result<(), String> {
    let ai_dir = project_dir.join(".ai");
    if !ai_dir.is_dir() {
        return Err(format!(
            "No .ai/ directory found in {}",
            project_dir.display()
        ));
    }

    let lock = acquire_task_lock(project_dir, "reset-template-state")?;
    for (filename, content) in pristine_template_files() {
        let p = ai_dir.join(filename);
        fs::write(&p, content).map_err(|e| format!("Failed to reset {}: {e}", p.display()))?;
    }
    lock.release();
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TemplateInfo {
    pub name: String,
    pub description: String,
    pub entry: String,
}

pub fn load_template_catalog(templates_dir: &Path) -> Vec<TemplateInfo> {
    let catalog_path = templates_dir.join("catalog.json");
    if let Ok(c) = fs::read_to_string(&catalog_path) {
        #[derive(serde::Deserialize)]
        struct Cat {
            templates: Vec<TemplateInfo>,
        }
        if let Ok(cat) = serde_json::from_str::<Cat>(&c) {
            return cat.templates;
        }
    }
    Vec::new()
}

pub fn is_safe_project_name(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." {
        return false;
    }
    if name.contains('/') || name.contains('\\') {
        return false;
    }
    name.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
}

pub fn apply_project_template(
    template_name: &str,
    templates_dir: &Path,
    project_dir: &Path,
) -> Result<(), String> {
    let src = templates_dir.join(template_name);
    if !src.is_dir() {
        return Err(format!(
            "Template '{}' not found at {}",
            template_name,
            src.display()
        ));
    }

    let app_src = src.join("app");
    let app_dst = project_dir.join("app");
    if app_src.is_dir() {
        copy_dir_recursive(&app_src, &app_dst)?;
    }

    let seed_ai = src.join(".ai");
    let target_ai = project_dir.join(".ai");
    if seed_ai.is_dir() {
        let _ = fs::create_dir_all(&target_ai);
        if let Ok(entries) = fs::read_dir(&seed_ai) {
            for entry in entries.flatten() {
                let target = target_ai.join(entry.file_name());
                let _ = fs::copy(entry.path(), target);
            }
        }
    }

    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst)
        .map_err(|e| format!("Failed to create dir {}: {}", dst.display(), e))?;

    let entries =
        fs::read_dir(src).map_err(|e| format!("Failed to read dir {}: {}", src.display(), e))?;

    for entry in entries.flatten() {
        let ft = entry.file_type().map_err(|e| e.to_string())?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());

        if ft.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path)
                .map_err(|e| format!("Failed to copy file {}: {}", src_path.display(), e))?;
        }
    }
    Ok(())
}

pub fn init_metadata(project_name: &str, project_dir: &Path) {
    let config_path = project_dir.join(".ai").join("project_config.md");
    if let Ok(c) = fs::read_to_string(&config_path) {
        let updated = c.replace("CHANGE_ME_PROJECT_NAME", project_name);
        let _ = fs::write(&config_path, updated);
    }

    let overview_path = project_dir.join(".ai").join("project_overview.md");
    if let Ok(c) = fs::read_to_string(&overview_path) {
        let updated = c.replace("CHANGE_ME_PROJECT_NAME", project_name);
        let _ = fs::write(&overview_path, updated);
    }
}

pub fn init_workspace(
    project_dir: &Path,
    project_name: &str,
    template: Option<&str>,
    templates_dir: Option<&Path>,
) -> Result<(), String> {
    if !is_safe_project_name(project_name) {
        return Err(format!(
            "Invalid project name '{}'. Allowed: letters, numbers, dots, underscores, hyphens.",
            project_name
        ));
    }

    if project_dir.exists() {
        return Err(format!(
            "Directory '{}' already exists. Choose another name or remove it.",
            project_dir.display()
        ));
    }

    fs::create_dir_all(project_dir).map_err(|e| format!("Could not create directory: {}", e))?;

    let ai_dir = project_dir.join(".ai");
    fs::create_dir_all(&ai_dir).map_err(|e| format!("Could not create .ai directory: {}", e))?;

    // Write pristine state files plus the durable init seeds
    // (ticket contract, project config, project overview) so a fresh
    // workspace is complete enough to pass `doctor` before Boss runs.
    for (filename, content) in init_seed_files() {
        let p = ai_dir.join(filename);
        let _ = fs::write(p, content);
    }

    if let (Some(t_name), Some(t_dir)) = (template, templates_dir) {
        apply_project_template(t_name, t_dir, project_dir)?;
    }

    init_metadata(project_name, project_dir);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_safe_project_names() {
        assert!(is_safe_project_name("my-app"));
        assert!(is_safe_project_name("app_123.test"));
        assert!(!is_safe_project_name(""));
        assert!(!is_safe_project_name("."));
        assert!(!is_safe_project_name(".."));
        assert!(!is_safe_project_name("foo/bar"));
        assert!(!is_safe_project_name("foo\\bar"));
    }

    #[test]
    fn resets_template_state_with_task_lock() {
        let temp_dir = std::env::temp_dir().join("va-bootstrap-test-reset");
        let ai = temp_dir.join(".ai");
        let _ = fs::create_dir_all(&ai);
        let _ = fs::write(ai.join("active_task.md"), "mutated content");

        reset_template_state(&temp_dir).expect("must reset successfully");
        let content = fs::read_to_string(ai.join("active_task.md")).unwrap();
        assert!(content.contains("First Feature"));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn init_seeds_every_file_doctor_requires() {
        let temp_dir =
            std::env::temp_dir().join(format!("va-bootstrap-test-init-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let project_dir = temp_dir.join("demo");

        init_workspace(&project_dir, "demo", None, None).expect("init must succeed");

        let ai = project_dir.join(".ai");
        // The files `doctor` hard-requires, plus the overview seed that
        // init_metadata post-processes.
        for f in [
            "active_task.md",
            "current_state.md",
            "ticket_contract.md",
            "project_config.md",
            "project_overview.md",
        ] {
            assert!(ai.join(f).is_file(), "fresh init must seed {f}");
        }

        // init_metadata fills the project name, so no placeholder remains
        // for doctor's "project configured" check to trip on.
        let config = fs::read_to_string(ai.join("project_config.md")).unwrap();
        assert!(config.contains("demo"), "project name must be filled in");
        assert!(
            !config.contains("CHANGE_ME_"),
            "no CHANGE_ME_ placeholder may survive init"
        );

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn reset_never_clobbers_durable_seed_files() {
        let temp_dir = std::env::temp_dir().join(format!(
            "va-bootstrap-test-reset-seeds-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&temp_dir);
        let project_dir = temp_dir.join("demo");
        init_workspace(&project_dir, "demo", None, None).expect("init must succeed");

        let ai = project_dir.join(".ai");
        let configured =
            "# ⚙️ Static Project Configuration Metadata\n- Project Name: demo (hand-tuned)\n";
        fs::write(ai.join("project_config.md"), configured).unwrap();
        let contract = fs::read_to_string(ai.join("ticket_contract.md")).unwrap();

        reset_template_state(&project_dir).expect("reset must succeed");

        // Volatile state is reset, durable seeds are untouched.
        let state = fs::read_to_string(ai.join("current_state.md")).unwrap();
        assert!(state.contains("Project Initialization"));
        assert_eq!(
            fs::read_to_string(ai.join("project_config.md")).unwrap(),
            configured
        );
        assert_eq!(
            fs::read_to_string(ai.join("ticket_contract.md")).unwrap(),
            contract
        );

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn reset_reports_template_write_failures() {
        let temp_dir = std::env::temp_dir().join("va-bootstrap-test-reset-error");
        let _ = fs::remove_dir_all(&temp_dir);
        let ai = temp_dir.join(".ai");
        fs::create_dir_all(&ai).unwrap();
        fs::create_dir_all(ai.join("active_task.md")).unwrap();

        let result = reset_template_state(&temp_dir);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("active_task.md"));

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
