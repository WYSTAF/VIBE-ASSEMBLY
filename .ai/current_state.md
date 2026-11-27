# Current Operational State

- **Active Milestone:** v2.7.0 Computer Use Phases 3–4 foundation: action protocol & safety policy core (dry-run only)
- **Release:** v2.7.0 - cross-platform `va-harness::computer_use`: ordered action protocol with fail-closed screenshot-to-physical coordinate conversion, deterministic ReadOnly/Mutating tiering, fail-closed `SafetyPolicy` (per-app AskEveryTime default, app/domain allowlists denying unknowns, credential/payment hard takeover with zero screenshots during takeover, batch pre-flight, step/duration/cost budgets, shared kill-switch, `&SafetyPolicy` prompt-injection boundary), `DesktopDriver` + deterministic `DryRunDriver`, mandatory post-action screenshot verification, and append-only JSONL audit log. CLI `computer-use policy|dry-run` and MCP `vibe_assembly_computer_use_dry_run` surfaces added. Duplicate `Cursor/*(1).svg` files removed. No OS input injection, no new dependencies; live Win32 `SendInput`/capture driver and the Phase 5 screenshot transcript stream remain pending for v2.8.0.
- **Current Assignment:** Complete - v2.7.0 Phases 3–4 foundation finalized for release.
- **Planning Status:** Complete.
- **Implementation Status:**
  - `va-core`: parser, single-writer task lock, allocator, model knowledge,
    real OpenAI-compatible chat-completions client with Vibe-Link headers,
    telemetry (cost, latency, cache, tok/s, backend), per-model
    `reasoning_effort` coercion, `local_node` (Vibe Local probe, LAN UDP
    discovery, token auth headers), hardware-aware runtime, bootstrap, and
    `modes.rs` (four modes, six language lenses, `ReasoningEffort` ladder,
    accents, contracts, guardrails, verification commands, manifest/extension
    detection).
  - `va-harness`: immutable session DAG with JSONL persistence, automatic
    compaction at 75% of the model window, think-trace eviction, head/tail
    observation slicing, pinned working-set tail, hash-anchored patcher with
    repeated-anchor rejection, RepoMap, diagnostic pinpointer, review, judge
    with language/mode guardrails, sandbox, tournament, Harness^2 surfaces,
    contrastive recovery, `.ai/EXPERIENCE.md`, the execution engine with
    read-only/stagnation enforcement, the production live planner
    (Boss -> Code -> Verify -> Debug -> Judge), and `computer_use` (Computer
    Use action protocol, fail-closed safety policy, dry-run driver,
    post-action screenshot verification, JSONL audit log).
  - `va-cli`: `vibe-assembly` with `status`, `models`, `doctor`, `init`,
    `reset`, `up`, `repomap`, `diagnose`, `run`, `prompt`, `chat`, `tui`/`top`,
    `profile`, `session`, `mcp`, `patch`, `blocks`, `fork`, `rollback`, and
    `compact`. `init` and `run --auto-combo` auto-seed `.ai/model_combo.txt`.
    `run` and `prompt` accept `--effort auto|low|medium|high|xhigh` and
    `harness inspect` shows the c1..c8 surfaces and lessons. `up` probes and
    spawns Vibe Router and Vibe Local and reports LAN Pocket Workers (human
    and `--json`); `doctor` checks the local inference node; `models` and
    auto-combo merge zero-cost local models when the router is offline.
    `computer-use policy [--json]` prints the default Computer Use safety
    policy and `computer-use dry-run <plan.json> [--json]` validates and
    simulates an action batch via `DryRunDriver` (never touches the OS);
    the MCP server adds the read-only `vibe_assembly_computer_use_dry_run`
    tool.
  - `va-desktop`: native GPUI 0.2.2 Liquid Glass default surface (persisted
    night/day palettes, hover nav with pinned Session/Changes/Editor/History
    drawer, fit-to-height sections, nav-clear card text, real command search,
    circular context ring, attachment cards, merged router/Vibe Local/LAN
    model catalogue with backend badges and $0/local blurbs, direct local
    chat routing when the router is offline, and tok/s + backend + $0.00
    telemetry in the Session drawer and status strip) plus the retokenized
    Paper & Ink
    workbench (ADR-019 layout) with real
    RepoMap/session-DAG/diagnostics/harness data, an 8-character block-hash
    editor and git diff view, an interactive assistant composer, a floating
    command palette, a real context-window meter, a shared native `ui_kit`,
    embedded brand/Windows icon assets, preview-only design samples, and the
    Computer Use Phases 1–2 visual overlay (`overlay/model.rs`, `raster.rs`,
    `win32.rs`) with `--overlay-demo`, DPI mapping, eased yellow cursor/trail,
    supplied rounded cursor assets, cursor halo/click rays, screen-edge glow,
    reduced motion, zero-idle frames, and `Esc` abort.
- **Verification Status:** 354 tests in the workspace (323 at v2.6.0 + 31 new
  Computer Use tests). Verified locally on Linux: formatting clean; clippy
  clean with `-D warnings` for va-core/va-harness/va-cli; 275 headless tests
  passing (va-core 88, va-harness 172, va-cli 15) with only the 2 pre-existing
  sandbox UDP-discovery failures in va-core `local_node_test` (identical on
  pristine v2.6.0 - UDP loopback is unavailable in the sandbox); release CLI
  builds and reports `vibe-assembly 2.7.0`. Full-workspace Windows gates run
  in GitHub Actions CI.
- **Resume Anchor:** n/a - wave verified and complete.
- **Blockers:** None.
