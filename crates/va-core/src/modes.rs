//! Execution modes and the programming-language lens.
//!
//! Vibe Assembly exposes four practical modes. They share one harness but
//! differ in permission boundary, prompt contract, verification command and
//! UI accent colour. Exactly one writer exists at a time (Code / Web / Debug);
//! Chat / Architect is strictly read-only.

use std::fmt;
use std::path::Path;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// The four production execution modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExecutionMode {
    /// Observe → Think → Patch → Verify → Judge.
    Code,
    /// HTML5 / CSS / Tailwind / TypeScript / React and `templates/`.
    Web,
    /// Read-only architecture, explanation and planning mode.
    Chat,
    /// Compiler diagnostics, root-cause analysis, security audit.
    Debug,
}

impl ExecutionMode {
    pub const ALL: [ExecutionMode; 4] = [
        ExecutionMode::Code,
        ExecutionMode::Web,
        ExecutionMode::Chat,
        ExecutionMode::Debug,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ExecutionMode::Code => "code",
            ExecutionMode::Web => "web",
            ExecutionMode::Chat => "chat",
            ExecutionMode::Debug => "debug",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ExecutionMode::Code => "Code",
            ExecutionMode::Web => "Web / Site Builder",
            ExecutionMode::Chat => "Chat / Architect",
            ExecutionMode::Debug => "Debug / Audit",
        }
    }

    /// Compact label for tab-like selectors.
    pub fn short_label(self) -> &'static str {
        match self {
            ExecutionMode::Code => "Code",
            ExecutionMode::Web => "Web",
            ExecutionMode::Chat => "Chat",
            ExecutionMode::Debug => "Debug",
        }
    }

    /// UI accent for headers, active borders, badges and buttons.
    pub fn accent_hex(self) -> &'static str {
        match self {
            ExecutionMode::Code => "#F5B800",
            ExecutionMode::Web => "#06B6D4",
            ExecutionMode::Chat => "#3B82F6",
            ExecutionMode::Debug => "#EF4444",
        }
    }

    /// Accent as 0xRRGGBB.
    pub fn accent_rgb(self) -> u32 {
        match self {
            ExecutionMode::Code => 0x00F5_B800,
            ExecutionMode::Web => 0x0006_B6D4,
            ExecutionMode::Chat => 0x003B_82F6,
            ExecutionMode::Debug => 0x00EF_4444,
        }
    }

    /// Chat / Architect is a hard read-only boundary: the engine refuses to
    /// apply patches in this mode.
    pub fn allows_writes(self) -> bool {
        !matches!(self, ExecutionMode::Chat)
    }

    /// Short role contract injected into the system prompt.
    pub fn contract(self) -> &'static str {
        match self {
            ExecutionMode::Code => {
                "Implement the active ticket with minimal, verifiable edits. \
                 One writer only; every change must pass verification and the judge."
            }
            ExecutionMode::Web => {
                "Build clean, accessible web frontends (HTML5, CSS, Tailwind, TypeScript, React). \
                 Prefer semantic markup, no inline event handlers, and responsive layouts."
            }
            ExecutionMode::Chat => {
                "You are strictly read-only. Explain, review and design using the repository map. \
                 Never emit patches, never write files, never run mutating commands."
            }
            ExecutionMode::Debug => {
                "Diagnose compiler and runtime failures from evidence, isolate the root cause, \
                 audit unsafe code, and propose the smallest corrective patch."
            }
        }
    }

    /// Banned tokens for this mode, enforced by the judge in addition to the
    /// language guardrails.
    pub fn mode_guardrails(self) -> Vec<(&'static str, &'static str)> {
        match self {
            ExecutionMode::Web => vec![
                ("onclick=", "inline event handlers are not allowed"),
                ("document.write(", "document.write is not allowed"),
                ("<font", "legacy <font> markup is not allowed"),
            ],
            ExecutionMode::Chat => Vec::new(),
            ExecutionMode::Code => Vec::new(),
            ExecutionMode::Debug => Vec::new(),
        }
    }
}

impl fmt::Display for ExecutionMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ExecutionMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "code" | "coder" => Ok(ExecutionMode::Code),
            "web" | "site" | "website" => Ok(ExecutionMode::Web),
            "chat" | "architect" | "plan" => Ok(ExecutionMode::Chat),
            "debug" | "audit" => Ok(ExecutionMode::Debug),
            other => Err(format!(
                "unknown mode `{other}` (expected code|web|chat|debug)"
            )),
        }
    }
}

/// Programming-language lens. `Auto` infers from the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LanguageLens {
    Auto,
    Rust,
    /// C and C++ share one lens; `Cpp` is an accepted alias.
    C,
    Python,
    TypeScript,
    Go,
}

impl LanguageLens {
    pub const ALL: [LanguageLens; 6] = [
        LanguageLens::Auto,
        LanguageLens::Rust,
        LanguageLens::C,
        LanguageLens::Python,
        LanguageLens::TypeScript,
        LanguageLens::Go,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            LanguageLens::Auto => "auto",
            LanguageLens::Rust => "rust",
            LanguageLens::C => "c",
            LanguageLens::Python => "python",
            LanguageLens::TypeScript => "ts",
            LanguageLens::Go => "go",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            LanguageLens::Auto => "Auto-Detect",
            LanguageLens::Rust => "Rust",
            LanguageLens::C => "C / C++",
            LanguageLens::Python => "Python",
            LanguageLens::TypeScript => "TypeScript / JS",
            LanguageLens::Go => "Go",
        }
    }

    /// Compact label for UI selectors.
    pub fn short_label(self) -> &'static str {
        match self {
            LanguageLens::Auto => "Auto",
            LanguageLens::Rust => "Rust",
            LanguageLens::C => "C/C++",
            LanguageLens::Python => "Python",
            LanguageLens::TypeScript => "TS/JS",
            LanguageLens::Go => "Go",
        }
    }

    /// Resolve `Auto` against the workspace contents.
    pub fn resolve(self, root: &Path) -> LanguageLens {
        match self {
            LanguageLens::Auto => Self::detect(root),
            other => other,
        }
    }

    /// Infer the dominant language from manifest files, then file extensions.
    pub fn detect(root: &Path) -> LanguageLens {
        if root.join("Cargo.toml").exists() {
            return LanguageLens::Rust;
        }
        if root.join("go.mod").exists() {
            return LanguageLens::Go;
        }
        if root.join("pyproject.toml").exists()
            || root.join("requirements.txt").exists()
            || root.join("setup.py").exists()
        {
            return LanguageLens::Python;
        }
        if root.join("package.json").exists() || root.join("tsconfig.json").exists() {
            return LanguageLens::TypeScript;
        }
        if root.join("CMakeLists.txt").exists()
            || root.join("Makefile").exists()
            || root.join("meson.build").exists()
        {
            return LanguageLens::C;
        }

        // Extension census, bounded so a huge tree cannot stall startup.
        let mut counts = [0usize; 5];
        let mut seen = 0usize;
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                if seen > 2_000 {
                    break;
                }
                let path = entry.path();
                if path.is_dir() {
                    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    if !matches!(
                        name,
                        ".git" | "target" | "node_modules" | ".venv" | "venv" | "dist" | "build"
                    ) {
                        stack.push(path);
                    }
                    continue;
                }
                seen += 1;
                match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
                    "rs" => counts[0] += 1,
                    "c" | "h" | "cc" | "cpp" | "cxx" | "hpp" => counts[1] += 1,
                    "py" => counts[2] += 1,
                    "ts" | "tsx" | "js" | "jsx" => counts[3] += 1,
                    "go" => counts[4] += 1,
                    _ => {}
                }
            }
        }
        let best = counts
            .iter()
            .enumerate()
            .max_by_key(|(_, count)| **count)
            .map(|(i, _)| i)
            .unwrap_or(0);
        match best {
            1 => LanguageLens::C,
            2 => LanguageLens::Python,
            3 => LanguageLens::TypeScript,
            4 => LanguageLens::Go,
            _ => LanguageLens::Rust,
        }
    }

    /// Language-appropriate verification command.
    pub fn verification_command(self, root: &Path) -> String {
        match self.resolve(root) {
            LanguageLens::Rust => "cargo check --all-targets".to_string(),
            LanguageLens::Go => "go build ./...".to_string(),
            LanguageLens::Python => "python -m compileall -q .".to_string(),
            LanguageLens::TypeScript => {
                if root.join("tsconfig.json").exists() {
                    "npx tsc --noEmit".to_string()
                } else {
                    "node --check .".to_string()
                }
            }
            LanguageLens::C => {
                if root.join("CMakeLists.txt").exists() {
                    "cmake --build build".to_string()
                } else if root.join("Makefile").exists() {
                    "make".to_string()
                } else {
                    "cc -fsyntax-only *.c".to_string()
                }
            }
            LanguageLens::Auto => "cargo check --all-targets".to_string(),
        }
    }

    /// `(banned token, human message)` pairs enforced by the judge.
    pub fn guardrails(self) -> Vec<(&'static str, &'static str)> {
        match self {
            LanguageLens::Rust => vec![
                (".unwrap()", "avoid unwrap() in production code"),
                ("panic!(", "avoid panic! in production code"),
                (".expect(", "avoid expect() in production code"),
            ],
            LanguageLens::Python => vec![
                (
                    "except:",
                    "bare except is not allowed; catch a specific exception",
                ),
                (
                    "except Exception: pass",
                    "swallowing exceptions is not allowed",
                ),
                ("eval(", "eval() is not allowed"),
            ],
            LanguageLens::C => vec![
                ("strcpy(", "strcpy() is unsafe; use a bounded copy"),
                ("strcat(", "strcat() is unsafe; use a bounded copy"),
                ("gets(", "gets() is unsafe and removed from modern C"),
                ("sprintf(", "sprintf() is unsafe; use snprintf()"),
                ("system(", "system() is not allowed in production code"),
            ],
            LanguageLens::TypeScript => vec![
                (": any", "avoid the any type"),
                ("@ts-ignore", "do not suppress type errors"),
                ("@ts-nocheck", "do not disable type checking"),
            ],
            LanguageLens::Go => vec![
                ("panic(", "avoid panic in production code"),
                ("_ = err", "do not discard errors"),
            ],
            LanguageLens::Auto => Vec::new(),
        }
    }

    /// Judge guidance appended to the review prompt for this language.
    pub fn judge_note(self) -> &'static str {
        match self {
            LanguageLens::Rust => {
                "Rust: reject unwrap/expect/panic in non-test code, and unsafe without justification."
            }
            LanguageLens::Python => {
                "Python: reject bare except, exception swallowing, eval, and mutable default arguments."
            }
            LanguageLens::C => {
                "C/C++: reject unbounded string functions, unchecked allocation, and pointer arithmetic without bounds."
            }
            LanguageLens::TypeScript => {
                "TypeScript: reject any, ts-ignore/ts-nocheck, and unhandled promise rejections."
            }
            LanguageLens::Go => "Go: reject discarded errors, panics in libraries, and goroutine leaks.",
            LanguageLens::Auto => "Reject placeholders, swallowed errors, and unsafe primitives.",
        }
    }
}

impl fmt::Display for LanguageLens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for LanguageLens {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" | "detect" => Ok(LanguageLens::Auto),
            "rust" | "rs" => Ok(LanguageLens::Rust),
            "c" | "cpp" | "c++" | "cc" | "clang" => Ok(LanguageLens::C),
            "python" | "py" => Ok(LanguageLens::Python),
            "ts" | "typescript" | "js" | "javascript" | "tsx" | "jsx" => {
                Ok(LanguageLens::TypeScript)
            }
            "go" | "golang" => Ok(LanguageLens::Go),
            other => Err(format!(
                "unknown language `{other}` (expected auto|rust|c|python|ts|go)"
            )),
        }
    }
}

/// Provider-facing reasoning effort, sent as `reasoning_effort` on OpenAI-
/// compatible chat completions. `Auto` omits the field so the router/provider
/// keeps its native default; the other levels trade latency and cost for
/// deeper reasoning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffort {
    /// Omit `reasoning_effort`; the model decides.
    #[default]
    Auto,
    Minimal,
    Low,
    Medium,
    High,
    XHigh,
}

impl ReasoningEffort {
    pub const ALL: [ReasoningEffort; 6] = [
        ReasoningEffort::Auto,
        ReasoningEffort::Minimal,
        ReasoningEffort::Low,
        ReasoningEffort::Medium,
        ReasoningEffort::High,
        ReasoningEffort::XHigh,
    ];

    /// Model-id classes that reject an explicit `reasoning_effort` outright:
    /// fast-tier models never receive the field. Shared by
    /// `resolve_for_model` and `supported_ladder` so the two never diverge.
    const NO_EFFORT_CLASSES: [&str; 9] = [
        "mini", "nano", "flash", "haiku", "fast", "llama", "mistral", "lite", "small",
    ];

    /// Families that honour `minimal`; elsewhere `Minimal` coerces up to
    /// `Low`, the least effort every reasoning model accepts.
    const MINIMAL_CAPABLE: [&str; 2] = ["gpt-5", "codex"];

    /// Families that honour `xhigh`; elsewhere `XHigh` coerces down to
    /// `High`.
    const XHIGH_CAPABLE: [&str; 5] = ["gpt-5", "codex", "o3", "o4", "opus"];

    fn in_class(id: &str, classes: &[&str]) -> bool {
        classes.iter().any(|class| id.contains(class))
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ReasoningEffort::Auto => "auto",
            ReasoningEffort::Minimal => "minimal",
            ReasoningEffort::Low => "low",
            ReasoningEffort::Medium => "medium",
            ReasoningEffort::High => "high",
            ReasoningEffort::XHigh => "xhigh",
        }
    }

    /// UI ladder label (Auto / Minimal / Fast / Balanced / Deep / Max).
    pub fn label(self) -> &'static str {
        match self {
            ReasoningEffort::Auto => "Auto",
            ReasoningEffort::Minimal => "Minimal",
            ReasoningEffort::Low => "Fast",
            ReasoningEffort::Medium => "Balanced",
            ReasoningEffort::High => "Deep",
            ReasoningEffort::XHigh => "Max",
        }
    }

    /// Resolve the requested effort against a concrete model.
    ///
    /// Returns `(wire_level, effective_level)`:
    /// - `wire_level` is the string to put in the request body, or `None` to
    ///   omit the field entirely.
    /// - `effective_level` is what the UI may honestly display; `None` means
    ///   the provider default (Auto) is in charge.
    ///
    /// Fail-closed coercion: fast-tier models (mini/nano/flash/haiku/llama/
    /// mistral classes) reject explicit effort, and some models reject
    /// `reasoning_effort` combined with tools, so both cases omit the field.
    /// `Minimal` is only honoured by the newest OpenAI families; elsewhere
    /// it coerces up to `Low`. `XHigh` is only advertised by the newest
    /// reasoning families; elsewhere it coerces down to `High`.
    pub fn resolve_for_model(
        self,
        model_id: &str,
        has_tools: bool,
    ) -> (Option<&'static str>, Option<ReasoningEffort>) {
        if self == ReasoningEffort::Auto {
            return (None, None);
        }
        let id = model_id.to_ascii_lowercase();
        if has_tools || Self::in_class(&id, &Self::NO_EFFORT_CLASSES) {
            return (None, None);
        }
        let effective = match self {
            ReasoningEffort::Minimal if !Self::in_class(&id, &Self::MINIMAL_CAPABLE) => {
                ReasoningEffort::Low
            }
            ReasoningEffort::XHigh if !Self::in_class(&id, &Self::XHIGH_CAPABLE) => {
                ReasoningEffort::High
            }
            other => other,
        };
        (Some(effective.as_str()), Some(effective))
    }

    /// The explicit levels a model supports, in ladder order, excluding
    /// `Auto` (which is always available: it just omits the field). This is
    /// the single source of truth UIs use to build a per-model effort
    /// ladder; it derives from the same class tables as `resolve_for_model`,
    /// so what the ladder offers is exactly what resolution honours.
    ///
    /// Fail-closed: fast-tier models support nothing, and unknown or custom
    /// ids get the conservative `[Low, Medium, High]` trio every reasoning
    /// model accepts — never `Minimal` or `XHigh` on a guess.
    pub fn supported_ladder(model_id: &str) -> Vec<ReasoningEffort> {
        let id = model_id.to_ascii_lowercase();
        if Self::in_class(&id, &Self::NO_EFFORT_CLASSES) {
            return Vec::new();
        }
        let mut ladder = Vec::with_capacity(5);
        if Self::in_class(&id, &Self::MINIMAL_CAPABLE) {
            ladder.push(ReasoningEffort::Minimal);
        }
        ladder.extend([
            ReasoningEffort::Low,
            ReasoningEffort::Medium,
            ReasoningEffort::High,
        ]);
        if Self::in_class(&id, &Self::XHIGH_CAPABLE) {
            ladder.push(ReasoningEffort::XHigh);
        }
        ladder
    }
}

impl fmt::Display for ReasoningEffort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ReasoningEffort {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Ok(ReasoningEffort::Auto),
            "minimal" => Ok(ReasoningEffort::Minimal),
            "low" | "fast" => Ok(ReasoningEffort::Low),
            "medium" | "balanced" => Ok(ReasoningEffort::Medium),
            "high" | "deep" => Ok(ReasoningEffort::High),
            "xhigh" | "x-high" | "max" => Ok(ReasoningEffort::XHigh),
            other => Err(format!(
                "unknown effort `{other}` (expected auto|minimal|low|medium|high|xhigh)"
            )),
        }
    }
}

/// The pair selected for one run: execution mode + language lens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceProfile {
    pub mode: ExecutionMode,
    pub language: LanguageLens,
    pub model: Option<String>,
    pub judge_model: Option<String>,
}

impl WorkspaceProfile {
    pub fn new(mode: ExecutionMode, language: LanguageLens) -> Self {
        Self {
            mode,
            language,
            model: None,
            judge_model: None,
        }
    }

    pub fn resolved_language(&self, root: &Path) -> LanguageLens {
        self.language.resolve(root)
    }

    pub fn allows_writes(&self) -> bool {
        self.mode.allows_writes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_accents_are_distinct_and_dark_theme_safe() {
        let accents: Vec<&str> = ExecutionMode::ALL.iter().map(|m| m.accent_hex()).collect();
        assert_eq!(accents.len(), 4);
        assert!(accents.iter().all(|a| a.starts_with('#')));
        for (i, a) in accents.iter().enumerate() {
            assert!(!accents[i + 1..].contains(a), "accents must be distinct");
        }
        assert_eq!(ExecutionMode::Code.accent_hex(), "#F5B800");
        assert_eq!(ExecutionMode::Web.accent_hex(), "#06B6D4");
        assert_eq!(ExecutionMode::Chat.accent_hex(), "#3B82F6");
        assert_eq!(ExecutionMode::Debug.accent_hex(), "#EF4444");
    }

    #[test]
    fn chat_mode_is_read_only() {
        assert!(!ExecutionMode::Chat.allows_writes());
        for mode in [
            ExecutionMode::Code,
            ExecutionMode::Web,
            ExecutionMode::Debug,
        ] {
            assert!(mode.allows_writes(), "{mode} must allow writes");
        }
    }

    #[test]
    fn mode_parsing_accepts_aliases_and_rejects_garbage() {
        assert_eq!("architect".parse(), Ok(ExecutionMode::Chat));
        assert_eq!("website".parse(), Ok(ExecutionMode::Web));
        assert_eq!("AUDIT".parse(), Ok(ExecutionMode::Debug));
        assert!("nope".parse::<ExecutionMode>().is_err());
    }

    #[test]
    fn language_auto_detects_rust_manifests() {
        let dir = std::env::temp_dir().join("va_lens_rust_detect");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Cargo.toml"), "[package]\nname=\"x\"\n").unwrap();
        assert_eq!(LanguageLens::Auto.resolve(&dir), LanguageLens::Rust);
        assert_eq!(
            LanguageLens::Rust.verification_command(&dir),
            "cargo check --all-targets"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn language_detects_python_ts_go_c_by_manifest_and_extension() {
        let cases = [
            ("pyproject.toml", "x = 1", LanguageLens::Python),
            ("package.json", "{}", LanguageLens::TypeScript),
            ("go.mod", "module x", LanguageLens::Go),
            ("CMakeLists.txt", "project(x)", LanguageLens::C),
        ];
        for (file, body, expected) in cases {
            let dir = std::env::temp_dir().join(format!("va_lens_{}", expected.as_str()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(file), body).unwrap();
            assert_eq!(
                LanguageLens::Auto.resolve(&dir),
                expected,
                "manifest {file} should select {expected:?}"
            );
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn language_guardrails_match_the_required_rules() {
        assert!(LanguageLens::Rust
            .guardrails()
            .iter()
            .any(|(p, _)| *p == ".unwrap()"));
        assert!(LanguageLens::Python
            .guardrails()
            .iter()
            .any(|(p, _)| *p == "except:"));
        assert!(LanguageLens::C
            .guardrails()
            .iter()
            .any(|(p, _)| *p == "strcpy("));
        assert!(LanguageLens::TypeScript
            .guardrails()
            .iter()
            .any(|(p, _)| *p == ": any"));
        assert!(LanguageLens::Go
            .guardrails()
            .iter()
            .any(|(p, _)| *p == "panic("));
    }

    #[test]
    fn language_parsing_accepts_cpp_and_golang() {
        assert_eq!("cpp".parse(), Ok(LanguageLens::C));
        assert_eq!("golang".parse(), Ok(LanguageLens::Go));
        assert_eq!("javascript".parse(), Ok(LanguageLens::TypeScript));
    }

    #[test]
    fn effort_parsing_accepts_wire_and_ui_names_and_rejects_garbage() {
        assert_eq!("auto".parse(), Ok(ReasoningEffort::Auto));
        assert_eq!("minimal".parse(), Ok(ReasoningEffort::Minimal));
        assert_eq!("low".parse(), Ok(ReasoningEffort::Low));
        assert_eq!("fast".parse(), Ok(ReasoningEffort::Low));
        assert_eq!("balanced".parse(), Ok(ReasoningEffort::Medium));
        assert_eq!("deep".parse(), Ok(ReasoningEffort::High));
        assert_eq!("XHIGH".parse(), Ok(ReasoningEffort::XHigh));
        assert_eq!("max".parse(), Ok(ReasoningEffort::XHigh));
        assert!("ultra".parse::<ReasoningEffort>().is_err());
        assert!("".parse::<ReasoningEffort>().is_err());
    }

    #[test]
    fn effort_wire_strings_and_labels_match_the_ladder() {
        let wire: Vec<&str> = ReasoningEffort::ALL.iter().map(|e| e.as_str()).collect();
        assert_eq!(
            wire,
            vec!["auto", "minimal", "low", "medium", "high", "xhigh"]
        );
        let labels: Vec<&str> = ReasoningEffort::ALL.iter().map(|e| e.label()).collect();
        assert_eq!(
            labels,
            vec!["Auto", "Minimal", "Fast", "Balanced", "Deep", "Max"]
        );
        assert_eq!(ReasoningEffort::default(), ReasoningEffort::Auto);
        for effort in ReasoningEffort::ALL {
            assert_eq!(effort.to_string().parse(), Ok(effort));
            let json = serde_json::to_string(&effort).unwrap();
            assert_eq!(json, format!("\"{}\"", effort.as_str()));
            assert_eq!(
                serde_json::from_str::<ReasoningEffort>(&json).unwrap(),
                effort
            );
        }
    }

    #[test]
    fn effort_auto_always_omits_the_field() {
        for model in ["gpt-5.2-codex", "claude-opus-4.6", "gpt-4o-mini", ""] {
            assert_eq!(
                ReasoningEffort::Auto.resolve_for_model(model, false),
                (None, None)
            );
        }
    }

    #[test]
    fn effort_passes_through_on_reasoning_models() {
        assert_eq!(
            ReasoningEffort::High.resolve_for_model("claude-sonnet-4.6", false),
            (Some("high"), Some(ReasoningEffort::High))
        );
        assert_eq!(
            ReasoningEffort::Low.resolve_for_model("gpt-5.2", false),
            (Some("low"), Some(ReasoningEffort::Low))
        );
        assert_eq!(
            ReasoningEffort::XHigh.resolve_for_model("gpt-5.2-codex", false),
            (Some("xhigh"), Some(ReasoningEffort::XHigh))
        );
        assert_eq!(
            ReasoningEffort::XHigh.resolve_for_model("claude-opus-4.6", false),
            (Some("xhigh"), Some(ReasoningEffort::XHigh))
        );
    }

    #[test]
    fn effort_xhigh_coerces_down_when_unsupported() {
        assert_eq!(
            ReasoningEffort::XHigh.resolve_for_model("claude-sonnet-4.6", false),
            (Some("high"), Some(ReasoningEffort::High))
        );
        assert_eq!(
            ReasoningEffort::XHigh.resolve_for_model("deepseek-r1", false),
            (Some("high"), Some(ReasoningEffort::High))
        );
    }

    #[test]
    fn effort_minimal_only_survives_on_capable_families() {
        // GPT-5 / Codex honour minimal on the wire.
        assert_eq!(
            ReasoningEffort::Minimal.resolve_for_model("gpt-5.5", false),
            (Some("minimal"), Some(ReasoningEffort::Minimal))
        );
        assert_eq!(
            ReasoningEffort::Minimal.resolve_for_model("gpt-5.2-codex", false),
            (Some("minimal"), Some(ReasoningEffort::Minimal))
        );
        // Everywhere else minimal coerces up to low, never down to omission.
        assert_eq!(
            ReasoningEffort::Minimal.resolve_for_model("claude-sonnet-4.6", false),
            (Some("low"), Some(ReasoningEffort::Low))
        );
        assert_eq!(
            ReasoningEffort::Minimal.resolve_for_model("some-custom-model", false),
            (Some("low"), Some(ReasoningEffort::Low))
        );
        // Fast-tier models still omit the field entirely.
        assert_eq!(
            ReasoningEffort::Minimal.resolve_for_model("gpt-4o-mini", false),
            (None, None)
        );
    }

    #[test]
    fn effort_ladder_is_empty_for_fast_tier_models() {
        for model in ["claude-haiku-4.5", "llama-3.3-70b", "gemini-2.5-flash"] {
            assert!(
                ReasoningEffort::supported_ladder(model).is_empty(),
                "{model} must offer no explicit levels"
            );
        }
        // "gpt-5-mini" names both a capable family and the mini class;
        // the no-effort class wins, fail-closed.
        assert!(ReasoningEffort::supported_ladder("gpt-5-mini").is_empty());
    }

    #[test]
    fn effort_ladder_matches_each_models_capabilities() {
        use ReasoningEffort::{High, Low, Medium, Minimal, XHigh};
        // GPT-5 family: the full ladder, minimal through xhigh.
        assert_eq!(
            ReasoningEffort::supported_ladder("gpt-5.5"),
            vec![Minimal, Low, Medium, High, XHigh]
        );
        // Opus honours xhigh but not minimal.
        assert_eq!(
            ReasoningEffort::supported_ladder("claude-opus-4.6"),
            vec![Low, Medium, High, XHigh]
        );
        // Unknown / custom ids get the conservative trio, nothing guessed.
        assert_eq!(
            ReasoningEffort::supported_ladder("some-custom-model"),
            vec![Low, Medium, High]
        );
        assert_eq!(
            ReasoningEffort::supported_ladder("claude-sonnet-4.6"),
            vec![Low, Medium, High]
        );
    }

    #[test]
    fn effort_ladder_agrees_with_resolution() {
        // Every offered level resolves to itself or a neighbour inside the
        // same ladder; every level outside the ladder coerces into it (or
        // omits, for Auto). The ladder and the resolver share class tables,
        // so this must hold for any id.
        for model in [
            "gpt-5.5",
            "claude-opus-4.6",
            "claude-sonnet-4.6",
            "some-custom-model",
            "deepseek-r1",
        ] {
            let ladder = ReasoningEffort::supported_ladder(model);
            assert!(!ladder.is_empty(), "{model} should offer levels");
            for effort in ReasoningEffort::ALL {
                let (_, effective) = effort.resolve_for_model(model, false);
                match effective {
                    None => assert_eq!(effort, ReasoningEffort::Auto),
                    Some(level) => assert!(
                        ladder.contains(&level),
                        "{model}: resolved {level} must be on its ladder {ladder:?}"
                    ),
                }
            }
            for level in &ladder {
                let (_, effective) = level.resolve_for_model(model, false);
                assert_eq!(
                    effective,
                    Some(*level),
                    "{model}: {level} must resolve to itself"
                );
            }
        }
    }

    #[test]
    fn effort_omitted_on_fast_tier_models_and_tool_conflicts() {
        for model in [
            "gpt-4o-mini",
            "gemini-2.5-flash",
            "gemini-2.5-nano",
            "claude-haiku-4.5",
            "llama-3.3-70b",
            "mistral-large",
        ] {
            assert_eq!(
                ReasoningEffort::High.resolve_for_model(model, false),
                (None, None),
                "{model} must not receive explicit reasoning_effort"
            );
        }
        assert_eq!(
            ReasoningEffort::Medium.resolve_for_model("gpt-5.2", true),
            (None, None),
            "tools + explicit effort must fail closed"
        );
    }
}
