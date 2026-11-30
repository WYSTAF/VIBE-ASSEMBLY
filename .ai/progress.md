# Project Progress

## Active Wave

- **v2.0.0 Production Hardening and Feature Completion (ADR-018)**
- Status: implementation complete; final verification gates green.
- **v2.7.1 (2026-11-30):** polish wave - one shared `va_core::quiet_command`
  (CREATE_NO_WINDOW) for every non-interactive desktop/harness spawn, so the
  GUI-subsystem desktop never flashes a console; the Liquid Glass workspace
  index feeds the command sheet's file results and the Editor drawer (real
  files from disk, harness block-hash outlines), with clean swaps across
  context switches and honest missing-folder reporting; ships the post-tag
  brand artwork (new square icon + regenerated Windows ICO) and the
  `init`/`doctor` seeding fix. Live WorkbenchState retargeting deferred to
  v2.8.0. 411 tests in the workspace (6 new); no dependencies added.
- **v2.7.0 (2026-11-27):** Computer Use Phases 3-4 foundation - cross-platform
  action protocol + fail-closed safety policy core in `va-harness`
  (`computer_use`), dry-run only: coordinate validation, per-app approval,
  allowlists, credential/payment takeover, budgets + kill-switch,
  `DryRunDriver`, post-action screenshot verification, JSONL audit; CLI
  `computer-use policy|dry-run` and MCP `vibe_assembly_computer_use_dry_run`.
  Duplicate `Cursor/*(1).svg` files removed. Live OS input injection and the
  Phase 5 transcript stream remain pending for v2.8.0. 354 tests in the
  workspace (31 new); no dependencies added.
- **v2.6.0 (2026-11-25):** Computer Use Phases 1–2 - pure overlay state, DPI
  transforms, eased motion, pre-click/click feedback, 16-point fading trail,
  premultiplied BGRA rasterizer, native Win32 click-through layered window,
  reduced-motion support, zero-idle redraws, `Esc` kill-switch, and
  `--overlay-demo`. Visual-only: no OS input injection. Phases 3–5 remain
  pending. 323 tests pass; no dependencies added.
- **v2.5.3 (2026-11-24):** CI and ecosystem alignment - GitHub Actions runs
  the full Windows workspace plus a headless Linux core/harness/CLI job; desktop
  version/help flags exit before GPUI, all launch options are documented, and
  unknown flags or missing values fail cleanly; `up` reports credentials or open
  local mode honestly instead of claiming token synchronization; Liquid Glass
  prioritizes `daily-free`/`free` router combos with `$0` labels and deduplicates
  model ids. 302 tests pass; no dependencies added.
- **v2.0.1 (2026-10-27):** rounded yellow brand icon adopted for the Windows
  executable and the in-app logo; desktop binary rebuilt and release refreshed.
- **v2.1.0 (2026-10-31):** Paper & Ink redesign applied to the shipped
  workbench (paper surfaces, ink text, brand-yellow chrome, chat-first canvas);
  design samples added behind `--design-preview*`, including Liquid Glass.
- **v2.2.0 (2026-10-31):** Liquid Glass promoted to the default desktop
  surface - chat rail, model pill, glass ask bar, auto-hide nav with
  hover/click drawer sections, context ring, command sheet, status chips. The
  Paper & Ink workspace workbench stays available via `--workbench` or a root
  path.
- **v2.3.0 (2026-10-31):** Liquid Glass polish pass - night/day theme toggle,
  full-bleed drawer under a solid frosted nav with a 24px gutter, circular
  context indicator, manual-only pinning, post-animation thread anchoring,
  Explorer-style attachment cards, and a seam-free composer stack.
- **v2.4.0 (2026-10-31):** Liquid Glass command search (titlebar and `Ctrl+K`),
  theme choice persisted across launches, full-height drawer sections, card
  text clear of the floating nav capsule so trailing stats and links stay
  usable, and compact-layout regression coverage in both themes.
- **v2.4.1 (2026-11-18):** thinking-effort wiring - the Liquid Glass thinking
  ladder maps to `ReasoningEffort`, persists per model in `preferences.conf`
  alongside the theme, coerces unsupported levels down and shows the coerced
  level on the model pill, and reaches real router requests via
  `LivePlannerConfig`; CLI `run`/`prompt` gain `--effort`; router endpoint
  (`/api/assignment`), CLI constants, `up` search paths, and MCP version made
  consistent.
- **v2.5.0 (2026-11-18):** Vibe Local ecosystem integration - `va-core::local_node`
  probes the local inference node (127.0.0.1:20129) and discovers LAN Pocket
  Workers over UDP `VIBE_DISCOVER_V1` (:20131); tok/s, backend, and zero-cost
  telemetry reach the live planner; CLI `up`/`doctor`/`models`/auto-combo
  integrate the local node; Liquid Glass merges router/local/LAN catalogues
  with backend badges, routes local turns directly to the node when the
  router is offline, and shows tok/s + backend + $0.00 in the Session drawer
  and status strip. Repository metadata moved to Chukar-AI/Vibe_Assembly.
- **v2.5.1 (2026-11-18):** deep-dive bug-fix wave (13 root causes): public
  `/v1/assignment` default + fallback ladder, real UDP announcement shape +
  worker enrichment, submit-time router liveness, env-aware/loopback-only
  `up` spawn, engine path confinement + atomic writes + honest step cap,
  sandbox pipe-drain/whitelist/300s timeout, MCP confinement + ambiguity
  rejection + persisted compaction. Org renamed to ChukarAI (origin,
  Cargo.toml, README updated).
- **v2.5.2 (2026-11-24):** seven root-cause hardening fixes: Git review checkpoints
  use temporary indexes and dangling commits without branch/index pollution;
  tree-vs-tree review deltas support unborn branches and deletions; unified-diff
  parsing is hunk-aware, offset/count correct, `/dev/null` aware, and does not
  confuse content with headers; Windows drive-letter compiler diagnostics parse
  correctly; portable-path tokenization requires a directory boundary;
  auto-combo fills missing roles with the role-best model; template reset write
  failures propagate. 298 tests pass; no dependencies added.
- Scope: real HTTP live planner, four execution modes with dynamic accents,
  language lens, auto-compaction at 75%, think-trace eviction, pinned working
  set, repeated-anchor rejection, spin-loop breaker, durable EXPERIENCE.md,
  per-mode model overrides, CLI `prompt`/`chat`, TUI and desktop selectors.

## Scope Guard

- Keep the pure-Rust four-crate workspace and the binary names
  `vibe-assembly` and `vibe-assembly-desktop`.
- No new runtime services, no browser process, no non-Rust package manager.
- Preserve the `.ai/` ticket contract and the session DAG semantics.

## Historical Waves

- **ADR-014 (2026-10-08):** migrated to a standalone pure-Rust Cargo workspace
  with `va-core`, `va-cli`, and `va-desktop`.
- **ADR-015 (2026-10-10):** added `va-harness` with the session DAG,
  hash-anchored patcher, review, judge, and engine.
- **ADR-016 (2026-10-18):** adaptive runtime, context compaction, Vibe-Link
  telemetry, universal gateway fallback, TUI, and MCP server.
- **ADR-017 (2026-10-19):** hash-anchored RepoMap, diagnostic pinpointer, live
  router planner, and speculative tournament.
- **ADR-018 (2026-10-23):** production hardening wave: real chat-completions
  planner, execution modes and language lens, automatic context compaction,
  reasoning-trace eviction, ambiguity/stagnation guards, EXPERIENCE.md,
  `prompt`/`chat`, and interactive desktop/TUI selectors.
- **ADR-020 (2026-11-08):** production wiring wave: `components` (c1..c8) and
  `recursive` (Propose -> Probe -> Compose) Harness² modules, `harness inspect`
  and `run --recursive-k`, MCP contrastive/experience tools, and live desktop
  execution (real composer, atomic hash-verified Accept, Revert, Judge, 75%
  compaction) with the Liquid Glass sample wiring removed.

## Verification

- `cargo fmt --all -- --check` - clean
- `cargo clippy -p va-core -p va-harness -p va-cli --all-targets -- -D warnings` - clean
  (Linux-local; the full-workspace Windows gate runs in CI); va-desktop
  clippy warning count 52 vs a pristine baseline of 53
- `cargo test --workspace` - 409 passed locally, 2 failed: only the
  pre-existing sandbox UDP-discovery pair in va-core `local_node_test`,
  identical on pristine 6d64dc3 and green in CI (411 total)
- `cargo build --release -p va-cli` - `vibe-assembly 2.7.1`
- `cargo check -p va-core -p va-harness --target x86_64-pc-windows-msvc` - clean
