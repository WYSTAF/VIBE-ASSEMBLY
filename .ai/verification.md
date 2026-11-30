# Verification Record & Proven Baselines

**Current feature proven:** v2.7.1 polish wave - one shared
`va_core::quiet_command` (CREATE_NO_WINDOW, `cfg(windows)`) on every
non-interactive desktop/harness spawn; the Liquid Glass workspace index
feeding the command sheet's file results and the Editor drawer (real files
from disk, `segment_blocks` outlines with `short_hash` FNV-1a hashes);
plus the shipped post-v2.7.0 brand artwork and `init`/`doctor` seeding fix.

**Test suites and checks executed (v2.7.1, Linux-local; Windows full-workspace
gates run in GitHub Actions CI):**

- [x] `cargo fmt --all -- --check`
- [x] `cargo clippy -p va-core -p va-harness -p va-cli --all-targets -- -D warnings`
- [x] `cargo clippy -p va-desktop --all-targets` - 52 warning lines vs a
      pristine baseline of 53 (no new warnings; the two
      `cloned_ref_to_slice_refs` hits in the new tests were fixed)
- [x] `cargo test --workspace --no-fail-fast` - 409 passed; the only
      failures are the 2 UDP-discovery tests in va-core `local_node_test`,
      identical on pristine 6d64dc3 in this sandbox (UDP loopback
      unavailable) and green in CI; 411 tests total
- [x] `cargo check -p va-core -p va-harness --target x86_64-pc-windows-msvc` -
      the `creation_flags` branch and the WinHTTP module type-check clean
- [x] `cargo build --release -p va-cli` - `vibe-assembly 2.7.1`
- [x] `git diff --check`
- [x] Spawn audit - every `Command::new` in va-desktop/va-harness/va-core
      classified: captured-output library spawns route through
      `va_core::quiet_command`; the URL openers were already quiet on
      Windows; no visible-terminal/editor spawn exists in these crates
- [x] Workspace search - active-workspace files appear as results and the
      fixture files are suppressed; quick tasks restore the built-in
      results; switching workspaces swaps the file set (5 desktop tests)
- [x] Workspace editor - an opened file's outline hashes equal
      `segment_blocks` + `short_hash` of the file's real contents; a
      missing folder yields an empty index and an error view, never a panic

**Previous feature proven (v2.7.0):** Computer Use Phases 3–4 foundation -
cross-platform action protocol (`ComputerAction`, `to_physical` fail-closed
conversion, ReadOnly/Mutating tiering), fail-closed `SafetyPolicy`
(AskEveryTime default, allowlists, credential/payment takeover, pre-flight,
budgets, kill-switch), `DryRunDriver`, mandatory post-action screenshot
verification, and the JSONL audit log. Dry-run only: no OS input injection.
Live `SendInput`/capture driver and Phase 5 remain pending for v2.8.0.

**Test suites and checks executed (v2.7.0, Linux-local; Windows full-workspace
gates run in GitHub Actions CI):**

- [x] `cargo fmt --all -- --check`
- [x] `cargo clippy -p va-core -p va-harness -p va-cli --all-targets -- -D warnings`
- [x] `cargo test -p va-core -p va-harness -p va-cli` - 275 passed locally;
      the only failures are the 2 UDP-discovery tests in va-core
      `local_node_test`, which fail identically on pristine v2.6.0 in this
      sandbox (UDP loopback unavailable) and pass in CI
- [x] `cargo build --release -p va-cli` - `vibe-assembly 2.7.0`
- [x] `git diff --check`
- [x] Computer Use protocol - uniform/fractional/offset-origin conversion;
      rejection of out-of-bounds, negative, NaN/infinite, zero/negative
      scale, and invalid bounds; tier classification for every variant;
      action JSON round-trip
- [x] Safety policy - AskEveryTime gates mutating batches (0 executed
      unapproved, executed when approved), read-only batches auto-run,
      unknown app denied, disabled mode denied, AutoRun allows, unknown
      domain denied / allowed domain passes (case-insensitive)
- [x] Takeover - password/payment flag, `Password` field hint, and `Payment`
      window title all require takeover; `[Takeover, Screenshot]` captures
      zero screenshots and audits `screenshot_skipped_takeover`
- [x] Bounded execution - stop on first driver failure, kill-switch before
      and mid-batch, step limit as a pre-execution error, cost limit,
      virtual-Wait duration limit, invalid coordinates rejected before any
      execution
- [x] Verification & audit - approved click is verified with differing
      before/after frame hashes; audit JSONL round-trips and appends
- [x] CLI/MCP - `computer-use policy --json` strict defaults; dry-run
      verdicts allowed / needs_approval / takeover_required / denied (bare
      array denied for the default unknown app, non-zero exit); MCP
      `vibe_assembly_computer_use_dry_run` verdicts + tools/list entry

**Previous feature proven (v2.6.0):** Computer Use Phases 1–2 - pure overlay state,
DPI transforms, eased motion, pre-click/click feedback, fading trail,
premultiplied BGRA rasterizer, native Win32 click-through layered window,
reduced motion, zero-idle redraws, `Esc` kill-switch, and `--overlay-demo`.
Visual-only: no OS input injection.

**Test suites and checks executed (v2.6.0):**

- [x] `cargo fmt --all -- --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo test --workspace` - 323 passed, 0 failed
- [x] `cargo build --release` - `vibe-assembly` and `vibe-assembly-desktop`
- [x] GitHub Actions CI workflow - Windows full workspace with Bash, stable
      Rust fmt/clippy, rust-cache, unlimited stack, release build and both
      executable `--version` smoke tests; Linux headless checks/tests/build for
      `va-core`, `va-harness`, and `va-cli` without GPUI desktop
- [x] Desktop argument parser - `--version`, `-V`, `--help`, `-h`,
      `--workbench --root .`, positional root, `--overlay-demo`, unknown flags,
      missing values, and complete help option coverage
- [x] Overlay model - screenshot-to-screen scaling, mixed-DPI offsets, bounds
      clamping, 300 ms cubic ease-out with exact endpoints, 200 ms pre-click ring,
      90 ms click squash, 16-point trail cap, 180 ms alpha decay/width taper,
      reduced-motion suppression, 1000 ms idle hide, 60 fps cap, zero-idle
      `needs_frame`, bounded action pill, typing park, hide, shared external
      kill-switch, and `Abort` command
- [x] Overlay rasterizer - nonzero cursor/ring/trail/cursor-halo/screen-glow
      emission, exact tip hotspot, supplied rounded 48 DIP cursor path,
      premultiplied `R,G,B <= A` invariant, old-frame clearing, and invalid scene
      rejection
- [x] Native overlay demo - Per-Monitor v2 context, primary-monitor physical
      bounds/DPI, click-through topmost non-activating tool window, top-down DIB,
      `UpdateLayeredWindow`, RAII cleanup, reduced-motion query, `Esc` polling,
      full ~2.5 s sequence, clean exit, and no OS input injection
- [x] Router `up` authentication reporting - configured credentials versus
      open local mode based on `auth.is_empty()`; no token-sync claim
- [x] `daily-free` and `free` catalogue entries are combos first with honest
      `$0` blurbs, and duplicate ids are removed
- [x] Review checkpoint preserves branch HEAD, commit count, real index, and
      working-tree status; checkpoints work on unborn branches
- [x] Review tree-vs-tree diffs include all deletions to an empty worktree and
      preserve `/dev/null` file paths
- [x] Unified-diff hunk offsets/counts, omitted counts, header-like added
      content, and no-newline markers parse correctly
- [x] Compiler diagnostics preserve Windows drive-letter paths, forward-slash
      paths, and colons in messages
- [x] Portable-path tokenization rejects sibling paths with textual prefixes
- [x] Auto-combo gap fill chooses each missing role's best model
- [x] Template reset propagates file-write failures with the affected filename
- [x] Desktop smoke test - a bare launch of the release binary installed at
      `target/release` opens the Liquid Glass workbench in the persisted theme;
      `--workbench` opens the Paper & Ink workspace workbench
- [x] Liquid Glass default surface - chat rail, model pill, glass ask bar,
      auto-hide nav with hover-opened Session/Changes/Editor/History panels,
      circular context ring, command sheet, and compact 1120x720 layout verified
      with pixel captures in both themes
- [x] Command sheet (Ctrl+K and titlebar click) - live input bridge, grouped
      filtering and ranking, arrow-key navigation, Enter to run, Esc to clear
      then close, click-outside dismissal, clear button, and no-results state
- [x] Theme preference persists to `%APPDATA%\Vibe Assembly\preferences.conf`
      and is restored on the next launch
- [x] Per-model thinking preference (`thinking.<model_id>=<effort>`) round-trips
      in `preferences.conf` without disturbing the theme or other models;
      malformed values fail closed to Auto
- [x] `ReasoningEffort` parsing, labels, serde round-trip, and per-model
      coercion (XHigh -> High, omission on fast-tier models and tool conflicts)
- [x] `reasoning_effort` JSON payload emission verified against the local mock
      HTTP server, including omission for Auto/unsupported models and coercion
      on every Boss/Code call through `LivePlannerConfig`
- [x] Model pill displays the coerced effective level (`Model · Deep (coerced)`)
      instead of claiming an unsupported level
- [x] Router endpoint consistency: `DEFAULT_ROUTER_PATH=/v1/assignment` (public)
      used by `models`, `doctor`, and `up` with env overrides; 401/404 fallback
      ladder proven against a mock guarded gateway; MCP `initialize` version
      equals `CARGO_PKG_VERSION`
- [x] LAN discovery parses the real Vibe Local announcement (`http_port`,
      hostname, no models): sender-IP preference, `/v1/models` enrichment of
      models/backend/device, and UDP-alive/HTTP-dead workers marked unreachable
- [x] Desktop router liveness re-probed at submit time (live listener detected,
      local override only when the router is truly offline)
- [x] Engine rejects drive-relative/ADS patch paths, aborts honestly at the
      step cap, and writes patches atomically
- [x] Sandbox drains >64KB output without pipe deadlock, keeps Windows
      command-resolution env vars, and defaults to a 300s verification timeout
- [x] MCP tools confine file paths to the workspace, reject ambiguous short
      hashes, persist `compact` as a DAG node, and write atomically
- [x] `probe_vibe_local` against a local mock TCP server (`GET /v1/models`):
      models, backend/device headers, endpoint URL; HTTP errors and garbage
      bodies fail closed to `None`
- [x] `discover_lan_workers` against a local mock UDP socket on an ephemeral
      port: `VIBE_DISCOVER_V1` probe answered with a JSON worker announcement;
      no listeners returns an empty list without error
- [x] Worker announcement parsing: JSON and key-value forms, sender-IP host
      fallback, backend normalization (`vulkan|cuda|cpu`), fail-closed on
      missing host/port and unknown backends
- [x] `X-Vibe-Local-Tok-Per-Sec`, `X-Vibe-Local-Backend`, and
      `X-Vibe-Router-Cost-Micros: 0` ingestion verified end-to-end through
      `LiveRouterPlanner` against the local mock HTTP server
      (`last_tok_per_sec`, `last_backend`, `last_cost_micros`)
- [x] CLI `doctor` reports the Vibe Local inference node (live/offline) and
      reachable LAN Pocket Workers; `up` probes/spawns both nodes and reports
      workers in human and `--json` output; `models`/auto-combo merge
      zero-cost local models when the router is offline
- [x] Desktop catalogue merging: router/local/LAN deduplicated by id (router
      wins collisions), local models tagged with Vulkan/CUDA/CPU/LAN badges
      and `$0 / local` blurbs; local-endpoint routing config verified
      (direct host/port, `/v1/chat/completions`, offline-mock disabled;
      malformed endpoints fail closed to the router)
- [x] Drawer sections fill the panel to the bottom edge and card text, stats,
      and row links stay clear of the floating nav capsule at 1440x900 and
      1120x720
- [x] Windows icon embedded at 16, 20, 24, 32, 40, 48, 64, 96, 128, and
      256 px; rounded transparent corners verified
- [x] Live HTTP integration test against a local mock OpenAI-compatible server
- [x] Compaction, think eviction, observation slicing, repeated-anchor,
      read-only, stagnation, language-lens, and EXPERIENCE.md tests
- [x] Theme preference round-trip, search filtering/ranking, and drawer reveal
      regression tests

**Runtime environment:**

- Rust stable MSVC toolchain with Visual Studio Build Tools (C++ workload)
- Windows 10/11 host; Linux builds use the same Cargo workspace
- State: `.ai/*.md` and `.ai/session.jsonl`
- Router: local OpenAI-compatible HTTP gateway

**Last date proven working:** 2026-11-30
