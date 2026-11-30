<p align="center">
  <img src="assets/vibe-assembly.svg" alt="Vibe Assembly" width="720">
</p>

# Vibe Assembly

[![XERJ Corpus Hub](https://img.shields.io/badge/XERJ_Corpus_Hub-Featured_Reference-10B981?style=flat-square)](https://hub.xerj.org/contributors/WYSTAF)
[![Rust](https://img.shields.io/badge/Rust-2021_Edition-F74C00?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-3B82F6?style=flat-square)](LICENSE)


**v2.7.0 - a production-hardened, pure-Rust multi-agent coding workspace closing the ChukarAI ecosystem triangle: Vibe Local zero-cost inference (127.0.0.1:20129) and LAN Pocket Workers (UDP :20131) are discovered, merged into the Liquid Glass model menu, and driven directly when the router is offline, with live tok/s and backend telemetry. Computer Use Phases 1–2 add a native Win32 click-through yellow cursor overlay with Per-Monitor v2 DPI mapping, eased motion, pre-click ring, click squash, fading ribbon trail, reduced-motion support, zero-idle redraws, and an `Esc` kill-switch. Phases 3–4 (v2.7.0) add the cross-platform action protocol and fail-closed safety policy core in `va-harness` — dry-run only: no mouse or keyboard input injection exists yet (live `SendInput` is planned for v2.8.0).**

Vibe Assembly lets small, focused agents build and maintain large software
projects without exhausting a single chat context. Roles communicate through a
regulated `.ai/` contract, and every edit passes through a deterministic,
hash-anchored execution harness.

**Current status:** 411 tests passing, clippy clean with `-D warnings`, both
release binaries build. GitHub Actions runs the full workspace on Windows and
the core/harness/CLI crates on headless Linux. There is no browser runtime,
webview, or Node/npm toolchain.

## The problem

Keeping an entire project history in one chat exhausts token limits, loses
architectural detail, and invites stale edits. The failure is contextual, not a
model-quality problem.

## The solution

Use focused roles that communicate through regulated markdown state in `.ai/`,
and execute every edit through a verifiable harness. Because each task starts
fresh and tickets are small, the limit moves from "chat length" to "ticket
size" - and tickets are small by design.

### Execution modes

| Mode | Accent | Writes | Purpose |
|---|---|---|---|
| Code | `#F5B800` amber | yes | Implement the active ticket with verification and judge gates |
| Web | `#06B6D4` cyan | yes | HTML5, CSS, Tailwind, TypeScript, React, and `templates/` |
| Chat | `#3B82F6` blue | **no** | Read-only architecture, explanation, and planning |
| Debug | `#EF4444` red | yes | Compiler diagnostics, root-cause analysis, security audit |

The default desktop surface is Liquid Glass: a near-black night canvas or a
warm paper day canvas, a chat rail, a centered model pill, a glass ask bar, and
a right-edge nav whose hover opens the Session, Changes, Editor, and History
drawer. A bare `vibe-assembly-desktop` launch opens it; `--workbench` (or a
repository path) opens the six-zone Paper & Ink editor workbench. The TUI and
both desktop surfaces also expose a live context meter.

### Planner roles

| Role | Responsibility |
|---|---|
| Boss | Chooses files, exact block hashes, and a verification command |
| Code | Authors complete block replacements |
| Debug | Repairs a failed verification from pinned diagnostics |
| Judge | Deterministic anti-slop gate, independent of the coding model |
| Chat | Answers questions without writing files |
| Agent | Documentation and release notes, written from disk evidence |

The live loop is:

```text
Observe -> Think (Boss) -> Patch (Code) -> Verify
        -> Debug on failure -> Judge -> Commit
```

## Requirements

- Rust stable (edition 2021).
- Windows: the MSVC toolchain and Visual Studio Build Tools with the C++ workload.
- A local OpenAI-compatible router for live runs. Offline mock runs need no router.
- No Node.js, npm, Electron, or browser runtime.

## Install

```bash
git clone https://github.com/ChukarAI/Vibe_Assembly.git
cd Vibe_Assembly

# Build both binaries
cargo build --release

# Optional: put `vibe-assembly` on PATH
cargo install --path crates/va-cli
```

The release binaries are:

- Windows desktop — **Vibe Assembly**: `Vibe Assembly.exe`
- Windows CLI — **Vibe Assembly CLI**: `vibe-assembly.exe`
- Linux CLI (x86_64, headless) — **Vibe Assembly CLI**: `Vibe Assembly CLI`

Linux currently ships the headless Vibe Assembly CLI only. The GPUI desktop
(Vibe Assembly) and Win32 computer-use overlay remain Windows-only.

Both CLIs support `--version` and `--help` without starting an interactive
runtime. Desktop also supports `-V` / `-h`, rejects unknown options, and lists
all launch and design-preview flags in its help output.

## Quick start

```bash
# From the repository root, so templates/ is discoverable
./target/release/vibe-assembly init my-project
cd my-project

# Inspect the workspace
vibe-assembly status          # ticket queue + resume point
vibe-assembly models          # model allocation for the six roles
vibe-assembly doctor          # workspace health check
vibe-assembly profile         # hardware specs and adaptive storage mode
vibe-assembly tui             # terminal dashboard with selectors (alias: top)

# Execute one task in a chosen mode and language lens
vibe-assembly prompt "Add a health endpoint and its test" \
  --mode code --lang rust

# One-shot read-only answer
vibe-assembly prompt "How is the session DAG persisted?" \
  --mode chat --lang rust --json

# Interactive read-only architect session
vibe-assembly chat --lang rust

# Full live loop with router auto-combo
vibe-assembly run --live --auto-combo --tournament

# Deterministic offline smoke run (never calls the router)
vibe-assembly run --offline-mock

# Default Liquid Glass desktop
cargo run -p va-desktop

# Paper & Ink editor workbench for a workspace
cargo run -p va-desktop -- --workbench --root . --mode web --lang ts

# Visual-only Computer Use overlay demo (Windows; Esc aborts)
cargo run -p va-desktop -- --overlay-demo
```

`init` and `run --auto-combo` auto-seed `.ai/model_combo.txt` when it is absent.
The file is gitignored because it is machine-local configuration.

### Liquid Glass surface (default)

A bare `vibe-assembly-desktop` launch opens the Liquid Glass surface. It is a
conversation-first canvas: a chat rail, a centered model pill, a glass ask bar
with Explorer-style attachment cards, and a floating right-edge nav that opens
the Session, Changes, Editor, and History drawer on hover. Opening a section
never pins it; only the drawer header's Pin chip (or its keyboard handler)
keeps it open. The drawer runs to the bottom of the window and card text stops
clear of the nav capsule, so counts, chevrons, and inline links stay readable
and clickable. The model pill opens a small model menu, and the context arc at the foot of
the nav blade — which expands into a full ring with a percentage label on
hover — shows the used window at a glance. Router `daily-free` and
`free` combos appear first as Daily Free with honest `$0` chain labels.

The rail also carries **Workspaces**: named project containers, each bound to
one or more source folders with a colour from an eight-colour palette, created
from the New Workspace sheet (name, folders, colour, optional file index).
Activating a workspace retargets the repository snapshot to its first folder,
scopes the chat list to that workspace's chats, and shows the workspace name
in the status bar; chats with no workspace live under **Quick Tasks**, for
no-setup work. Deleting a workspace never deletes its chats — they become
quick tasks. Switching workspaces plays a pixel dot-dissolve over the
conversation region, tinted with the destination workspace's colour: a single
canvas element, timer-stepped at ~30 steps per second for 700 ms with the
content swapping at peak coverage, and skipped entirely when reduced motion
is on. The optional index is a bounded scan (skips `.git` / `target` /
`node_modules`, capped at 2,000 files) whose count shows in the rail footer.

The model menu's **+** opens **Add Provider**. Thirteen presets with real
brand icons (OpenAI, Anthropic, DeepSeek, OpenRouter, Google Gemini, xAI,
Mistral, Groq, Ollama, LM Studio, plus the Vibe Router, 9Router, and
OmniRoute routers) prefill the provider name and base URL; one form takes
name, base URL, API key (always masked), and model ID, plus the thinking
levels the model supports. A segmented protocol toggle selects the OpenAI or
Anthropic wire format, with smart detection from the URL or key prefix
(`anthropic.com` or an `sk-ant-` key means Anthropic) that never overrides a
manual choice. Custom providers persist in `preferences.conf` and run live:
`http` endpoints directly, and `https` endpoints on Windows through the
operating system's WinHTTP TLS stack (other platforms fail closed to the
offline mock). The Anthropic format speaks the native Messages API
(`x-api-key` + `anthropic-version`), not a compatibility shim.

The titlebar sun/moon toggle rewrites the palette across the canvas, panes,
drawer, composer, nav, and shadows. The choice is stored in
`%APPDATA%\Vibe Assembly\preferences.conf` and restored on the next launch.
`Ctrl+K` or the titlebar field opens instant search across chats, files,
panels, and commands: arrow keys navigate, Enter opens, Esc clears then closes,
and clicking outside dismisses the sheet.

The ask bar proofreads the prompt like a spellchecker. A bundled dictionary and
commonness bands catch ordinary typos the curated list has never seen, and each
one gets a wavy underline plus a quiet footer chip offering the nearest fix
(`teh → the` plus a `Tab` keycap); `Tab` or a click applies it, then the chip
moves to the next typo. Known contractions and stock misspellings are also
corrected on send with a transient "N typos fixed" note, while dictionary-only
suggestions stay opt-in so names and project jargon are never rewritten
silently. Code spans, paths, URLs, handles, identifiers, and non-ASCII text are
left alone.

### Computer Use visual overlay (Phases 1–2)

`vibe-assembly-desktop --overlay-demo` runs a deterministic ~2.5-second Windows
overlay demo without opening GPUI. A separate native Win32 layered window is
topmost, click-through, non-activating, and hidden from Alt-Tab. It draws the
brand-yellow agent cursor with a dark outline, eased movement, a pre-click ring,
click squash, and a fading ribbon trail while leaving the native OS cursor
visible and untouched.

Coordinates are treated as untrusted screenshot-space values, scaled with the
capture/monitor DPI factor, offset to physical monitor pixels, and clamped to
monitor bounds. The supplied rounded cursor assets are yellow with a soft cursor
halo, click rays, and a subtle yellow screen-edge glow. Rendering uses a pure Rust
premultiplied BGRA buffer presented through `UpdateLayeredWindow`; active redraws
are capped at 60 fps and idle state burns zero frames. Windows reduced-motion preferences disable the trail, and
`Esc` or the shared atomic kill-switch aborts immediately.

This phase is **visual-only**. It contains no `SendInput`, mouse synthesis, or
keyboard synthesis. The Phase 3–4 protocol and safety foundation ships in
v2.7.0 (next section, dry-run only); live input injection and the Phase 5
screenshot transcript stream are not implemented yet.

### Computer Use action protocol & safety core (Phases 3–4, dry-run only)

`va-harness::computer_use` implements the Computer Use action protocol and
fail-closed safety policy from `DEEP_RESEARCH_COMPUTER_USE.md` as pure,
cross-platform Rust — no OS calls, no new dependencies:

- **Protocol:** an ordered `ComputerAction` batch (`screenshot`, `move`,
  `click`, `double_click`, `drag`, `scroll`, `keypress`, `type`, `wait`,
  `takeover`) with screenshot-space coordinates treated as untrusted and
  converted by `to_physical` (`round((point - origin) * scale)`, fail-closed
  on non-finite, negative, or out-of-bounds values). Read-only actions
  (`screenshot`/`move`/`wait`) are tiered separately from mutating ones.
- **Safety policy:** per-app approval modes (`ask_every_time` default,
  `auto_run`, `disabled`), app/domain allowlists that deny unknown targets,
  a hard takeover block for credential/payment fields (never auto-run, never
  screenshotted during takeover), whole-batch pre-flight gating, step /
  duration / cost budgets, and a shared kill-switch checked before every
  action. Screen content can never widen the policy: runners take
  `&SafetyPolicy`, never `&mut`.
- **Verification & audit:** mutating actions are bracketed by screenshots and
  only count as verified when the after-capture succeeds; every attempt is
  recorded as a structured `AuditEntry` (JSONL, `.ai/computer_use_audit.jsonl`).

Try it without touching the OS:

```bash
# Print the default safety policy
vibe-assembly computer-use policy --json

# Validate + simulate a plan through the policy and the DryRunDriver
vibe-assembly computer-use dry-run plan.json --json
```

A plan is either a bare array of actions, or an object with `target`,
`actions`, `approved`, `scale`, `bounds`, and optional `policy` overrides
(`allowed_apps`, `allowed_domains`, `app_modes`):

```json
{
  "target": { "app_name": "TestApp", "window_title": "Doc", "domain": null,
              "field_hint": null, "is_password_or_payment": false },
  "policy": { "allowed_apps": ["TestApp"] },
  "approved": false,
  "actions": [{ "type": "screenshot" }, { "type": "wait", "ms": 250 }]
}
```

Verdicts are `allowed`, `needs_approval`, `takeover_required`, or `denied`.
The same dry-run is exposed to other agents as the read-only MCP tool
`vibe_assembly_computer_use_dry_run`. Live OS input injection (`SendInput`)
and a Win32 capture driver remain planned for v2.8.0.

### Paper & Ink editor workbench

Pass `--workbench` (or a repository path) for the six-zone editor workbench,
built on the same native GPUI stack. Its six zones are:

- a 32px titlebar with workspace breadcrumbs, symbol, block hash, router state,
  dock toggles, command-palette button, and native window controls;
- a 36px activity strip plus a 260px project / outline / session dock;
- a flexible editor with tabs, an 8-character block-hash gutter, Code and Diff
  views, and an inline patch preview;
- a 180px bottom drawer for pinned compiler Problems, Verify Output, and the
  Harness² c1..c8 overlays;
- a 390px assistant panel with collapsible Observe / Think / Patch / Verify /
  Judge rows and an interactive composer;
- a 24px status bar for mode, language lens, `.ai` lock, branch, DAG spend and
  latency, and the context watermark.

The composer accepts typed text, Space, Backspace, Enter to submit, and
Shift+Enter for a newline. Mode, language, and model pills cycle real state;
the judge badge toggles independently. Chat / Architect is enforced read-only:
it produces an answer but never stages a patch. Keybindings: `Ctrl+P` command
palette, `Ctrl+B` left dock, `Ctrl+J` bottom drawer, `Ctrl+Shift+A` assistant,
`Ctrl+W` close tab, `Ctrl+Q` quit.

The workbench is backed by real workspace data: the file tree, RepoMap symbols,
64-bit FNV-1a `segment_blocks` hashes, the immutable session DAG,
`ExperienceStore` lessons, pinned diagnostics, and the eight harness surfaces.
Shared presentation primitives live in `crates/va-desktop/src/ui_kit`; the
supplied rounded yellow brand mark is embedded as a GPUI asset, and the Windows
executable carries the matching multi-size application icon.
Inline diffs come from `git diff` or `git show HEAD` and fall back to a session
patch summary. The desktop never fabricates a diff. The composer runs the real
`va-harness` live planner/engine (with a deterministic local fallback when the
router is offline), and `Accept changes` writes a hash-verified patch atomically
and advances the session DAG; `Revert` rolls back to the last verified node.
Chat / Architect remains a hard read-only boundary.

## Command reference

| Command | Purpose |
|---|---|
| `status` | Show the ticket queue and resume point (default command) |
| `models` | Resolve model allocations for the six roles |
| `doctor` | Run a workspace health check |
| `init <name>` | Create a workspace, optionally with `--template <name>` |
| `reset` | Reset volatile `.ai/` state to pristine template defaults |
| `up` | Ensure Vibe Router + Vibe Local readiness, report authentication status, and discover LAN workers |
| `repomap` | Print the token-budgeted, hash-anchored repository symbol map |
| `diagnose` | Run compiler checks and pinpoint errors to block hashes |
| `run` | Run the harness execution loop |
| `prompt <text>` | Run one task in a chosen mode and print the result |
| `chat` | Start an interactive read-only architect chat |
| `tui` / `top` | Launch the terminal dashboard with mode, language, and model selectors |
| `profile` | Display detected hardware capabilities and storage strategy |
| `session` | Inspect or mutate the transactional session DAG |
| `mcp` | Start the Model Context Protocol server over stdio |
| `patch` | Apply a hash-anchored patch by block hash |
| `blocks` | List block hashes in a file |
| `harness inspect` | Show the c1..c8 surfaces, per-task overlays, and EXPERIENCE.md lessons |
| `computer-use policy` | Print the default Computer Use safety policy (dry-run core) |
| `computer-use dry-run <plan.json>` | Validate and simulate a Computer Use action batch against the safety policy without touching the OS |

`--root <path>` is a global option. Commands that support machine-readable
output list `--json` in their `--help` (for example `up`, `repomap`, `diagnose`,
`prompt`, `profile`, and the `session` subcommands).

## Thinking effort

`run` and `prompt` accept `--effort auto|minimal|low|medium|high|xhigh`
(default `auto`). In Liquid Glass, the model menu's thinking control is a
stepped slider with an Auto orb, and the ladder it offers is per model:
`va-core`'s supported ladder for that model family (Minimal through Max), so
a model with no thinking support shows no slider at all. Capability data
wins over the built-in table, in this order: the levels declared for a
custom provider, then the Router's per-model `effort_levels` from
`/v1/models`, then — for Router combos — the intersection of the member
models' ladders. The choice persists per model in
`%APPDATA%\Vibe Assembly\preferences.conf`. Unsupported levels coerce down
honestly: fast-tier models (mini/nano/flash/...) omit `reasoning_effort`
entirely, Minimal rises to Fast outside the newest OpenAI families, and Max
falls back to Deep unless the model class supports it. The model pill shows
the coerced effective level.

## Language lens

`--lang auto|rust|c|python|ts|go` selects a language lens. `auto` resolves from
manifests (`Cargo.toml`, `go.mod`, `pyproject.toml`, `package.json`,
`CMakeLists.txt`) and a bounded extension census. Each lens supplies a
verification command and judge guardrails:

| Lens | Verification example |
|---|---|
| Rust | `cargo check --all-targets` |
| C / C++ | `cmake --build build`, `make`, or `cc -fsyntax-only *.c` |
| Python | `python -m compileall -q .` |
| TS / JS | `npx tsc --noEmit` or `node --check .` |
| Go | `go build ./...` |

## The `.ai/` contract

`.ai/active_task.md` holds the queue and exactly one Active Ticket pointer, the
sole execution authority ([ADR-007](.ai/decisions.md)). Each ticket carries an
allowlist, verification-gated steps, and append-only `relay_notes`.

A step counts as verified only when a single note references that step and
carries success evidence. The resume point is the first unverified step, so an
interrupted session resumes exactly where it stopped. Durable recovery lessons
live in `.ai/EXPERIENCE.md`; the trajectory DAG lives in `.ai/session.jsonl`.

## The execution harness

`va-harness` makes agent edits safe to trust.

| Module | Role |
|---|---|
| `session` | Append-only transactional trajectory DAG with per-node hashes, fork, rollback, replay, JSONL persistence, auto-compaction at 75%, think-trace eviction, observation slicing, and a pinned working-set tail |
| `patcher` | Edits address per-block hashes, never line numbers. Whole-file drift assertion, 1-hop recovery, and hard rejection of ambiguous or repeated anchors |
| `repomap` | Token-budgeted workspace symbol scanner binding functions, structs, traits, and classes to deterministic block hashes |
| `diagnostics` | Dual-format compiler pinpointer (`cargo --message-format=json` and text) mapping error spans to block hashes and snippets |
| `review` | Git checkpoints via temporary indexes and dangling commits (no branch/index pollution), tree-vs-tree deltas including unborn branches and deletions, and hunk-aware unified-diff parsing |
| `judge` | Deterministic gate: slop comments, placeholders, unsafe primitives in production, import-only churn, excessive churn, trailing whitespace, plus language and mode guardrails. One targeted retry, then abort |
| `sandbox` | Confined command execution with wall-clock timeouts, directory confinement, and bounded output |
| `tournament` | Multi-branch speculative runner scoring candidates by warnings and line churn, merging the winner into the DAG |
| `experience` | Harness^2 c1..c8 surfaces with strict reset-to-base, contrastive recovery, and durable `.ai/EXPERIENCE.md` lessons |
| `components` | The eight modular harness surfaces (`c1..c8`) loaded from `va-core::prompts`, with per-task overlays in `.ai/harness_overlays/<task_id>/` and strict reset-to-base isolation |
| `recursive` | `Propose -> Probe -> Compose` contrastive loop: zero-overhead fast path, failure/opt-in probing, two-branch DAG fork, and evidence-scored merge |
| `live_planner` | Real `POST /v1/chat/completions` Boss -> Code -> Verify -> Debug -> Judge loop with Vibe-Link headers and telemetry |
| `computer_use` | Computer Use action protocol + fail-closed safety policy core: coordinate validation, per-app approval, allowlists, credential/payment takeover, budgets + kill-switch, `DesktopDriver`/`DryRunDriver`, post-action screenshot verification, JSONL audit log (dry-run only, no OS input injection) |
| `engine` | Orchestration with auto-compaction, read-only enforcement, stagnation detection, and judge-verified hashes |

Useful harness commands:

```bash
# Router readiness and authentication status
vibe-assembly up

# Discover symbols and block hashes
vibe-assembly repomap --max-tokens 2048

# Pinpoint compiler diagnostics to block hashes
vibe-assembly diagnose

# Discover block hashes in one file
vibe-assembly blocks src/main.rs

# Patch by hash (4-hex short form or full 64-bit value)
vibe-assembly patch src/main.rs --target 159A "pub fn beta(y: i32) -> i32 { y * 42 }"

# Or pipe a multi-line replacement on stdin
vibe-assembly patch src/main.rs --target 159A < replacement.txt

# Session DAG operations
vibe-assembly session status --json
vibe-assembly session rollback --to-verified
vibe-assembly session compact --from 2 --to 4 --summary "Collapsed failed attempts"

# MCP server over stdio
vibe-assembly mcp
```

## Router integration

`va-core::router_client` performs a real OpenAI-compatible
`POST /v1/chat/completions` over raw HTTP/1.1. It does not implement TLS; point
it at a local router or a TLS-terminating proxy.

Requests carry `X-Vibe-Role`, `X-Vibe-Node-Id`, `X-Vibe-Profile`, and
`X-Vibe-Retry`, plus optional `Authorization: Bearer` or `X-API-Key`. Cost and
latency are read from `X-Vibe-Router-Cost-Micros` / `X-VR-Cost-Micros` and the
matching latency headers, then recorded in the session DAG. Vibe Local turns
also report `X-Vibe-Local-Tok-Per-Sec` and `X-Vibe-Local-Backend`
(`vulkan|cuda|cpu`) with zero cost.

The Router's capability annotations are consumed, not just its model ids:
the per-model `effort_levels` and combo member lists advertised on
`/v1/models` feed the desktop's thinking ladders (see Thinking effort).

Credential discovery is environment-first. If no environment credential is
configured, Assembly still checks legacy local token-file locations for
compatibility. Vibe Router does not generate or synchronize those files; an
unauthenticated local router needs no token, while an auth-enabled router
requires the operator to configure credentials.

Common environment variables:

| Variable | Purpose |
|---|---|
| `VIBE_ROUTER_HOST` / `VIBE_ROUTER_PORT` | Router address (default `127.0.0.1:20128`) |
| `VIBE_ROUTER_PATH` | Assignment endpoint path (default `/v1/assignment`, public; falls back to the admin-guarded `/api/assignment` and `/v1/models`) |
| `VIBE_ROUTER_CHAT_PATH` | Chat completions path (default `/v1/chat/completions`) |
| `VIBE_ROUTER_TOKEN` / `VIBE_ROUTER_BEARER` / `NINEROUTER_API_KEY` | Router bearer credentials (environment-first) |
| `VIBE_ROUTER_API_KEY` / `VIBE_ROUTER_KEY` | Router API-key credentials (environment-first) |
| `VIBE_MODE` / `VIBE_LANG` / `VIBE_MODEL` | Initial desktop selectors (CLI and TUI use flags) |
| `VIBE_ASSEMBLY_PROFILE` | Force `auto`, `vps`, `portable`, or `workstation` |

Model resolution order: pinned `--model`, per-mode override
(`.ai/models/<mode>.txt` or `.ai/model_<mode>.txt`), live router assignment,
`.ai/model_combo.txt`, then a conservative default. The judge is always
deterministic and independent; `--judge-model` is reported for audit and display.

## Vibe Local integration

`va-core::local_node` closes the ChukarAI ecosystem triangle (Vibe Assembly
+ Vibe Router + Vibe Local) with zero new dependencies:

- `probe_vibe_local` queries `GET /v1/models` on the local inference node
  (default `127.0.0.1:20129`) over raw HTTP/1.1 and reports models, backend,
  and device. Unreachable or malformed nodes fail closed to offline.
- `discover_lan_workers` broadcasts `VIBE_DISCOVER_V1` over UDP to
  `255.255.255.255:20131` plus loopback and parses JSON or key-value Pocket
  Worker announcements (including Vibe Local's real `http_port` + hostname
  shape; the sender IP wins over unresolvable hostnames). Announced workers
  are then enriched through their own `GET /v1/models`; no replies is a
  normal empty result.
- `up` probes both nodes, spawns `vibe-local serve` from sibling release
  paths when offline, and reports LAN workers in human and `--json` output;
  `doctor` checks the local node informationally; `models` and
  `run --auto-combo` merge zero-cost local models when the router is offline.
- Liquid Glass merges router, local, and LAN catalogues without duplicates,
  badges local models (`Vulkan` / `CUDA` / `CPU` / `LAN`, `$0 / local`), and
  routes composer turns directly to the node's `/v1/chat/completions` when
  the router is offline. After a local turn the Session drawer and status
  strip show live tok/s, the backend, and `$0.00` spend.

| Variable | Purpose |
|---|---|
| `VIBE_LOCAL_HOST` / `VIBE_LOCAL_PORT` | Local node address (default `127.0.0.1:20129`) |
| `VIBE_LOCAL_DISCOVERY_PORT` | LAN UDP discovery port (default `20131`) |
| `VIBE_LOCAL_TOKEN` | Sent as `X-Vibe-Local-Token` and `Authorization: Bearer` |

## Context safety

- Auto-compaction triggers at 75% of the active model's context window.
- Older verified steps and failed retries collapse into surface summaries while
  the DAG remains intact for `replay()` and `rollback_to_last_verified()`.
- Reasoning traces are evicted from prompts but retained in DAG nodes.
- Large observations render head 30 + `[... elided N lines ...]` + tail 30.
- In the live loop, the prompt ends with fresh block hashes and line ranges for
  modified files.
- Two identical failures trigger `StagnationDetected`; policy can pivot or
  escalate to `SpeculativeTournament`.

## Safety model

- Chat mode is a hard read-only boundary enforced by the engine, not a prompt hint.
- The active ticket, including its `files_allowed` list, is injected into the
  planner context; the sandbox confines command execution to the workspace root.
- Ambiguous or repeated block anchors are rejected rather than guessed.
- A normal live run never fabricates edits. Deterministic synthesis is available
  only through tests or the explicit `--offline-mock` flag.
- Live-run cost and latency telemetry is recorded in the local session DAG.

## Hardware-aware runtime

- **Disk-first VPS mode** (`--profile vps`, or available RAM < 1 GB): bounded
  workers and disk-streamed state to keep resident memory low.
- **RAM-first portable mode** (`--profile portable`, host RAM >= 4 GB): hydrate
  state into RAM, perform intermediate edits in memory, and flush on verified
  checkpoints with crash-safe atomic writes to reduce flash wear.
- **Drive-letter independence:** workspace-relative paths normalize through the
  `{{PORTABLE_ROOT}}` token.
- **Universal gateway fallback:** if the assignment endpoint returns 404, the
  client queries `GET /v1/models` and computes a six-role allocation heuristically.

## Development

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release
```

GitHub Actions runs the full workspace on Windows (with unlimited Bash stack)
and excludes Windows-targeted GPUI on Linux, where `va-core`, `va-harness`, and
`va-cli` are checked and tested headlessly. On Windows with limited resources,
append `-j 2` to Cargo commands.

Current workspace: **411 tests passing**, clippy clean, both release binaries
built. GitHub Actions verifies the Windows workspace and the headless Linux
core/harness/CLI crates. The live HTTP planner is tested against a local mock
OpenAI-compatible TCP server; unit tests cover compaction, think-trace eviction,
observation slicing, repeated anchors, read-only enforcement, stagnation
escalation, language detection, `EXPERIENCE.md` round-tripping, desktop CLI
parsing/early exits, the Computer Use overlay (DPI conversion, eased motion,
pre-click/click timing, trail cap/decay/reduced motion/idle, kill-switch,
premultiplied BGRA invariant, cursor/ring/trail emission), and the desktop
workbench (real block hashes, mode/language/model cycling, read-only Chat, dock
toggles, composer submission, curated and dictionary-backed prompt typo
detection, persisted theme preferences, search filtering/ranking, drawer
reveal math, workspace switching with per-context chat filtering,
workspace-index search and editor wiring, console-free subprocess
spawning, custom-provider presets with protocol detection, Anthropic/OpenAI
direct-endpoint wire formats, and the pixel-dissolve wave math).

## Troubleshooting

- **Router offline:** run `vibe-assembly up`, then check the `VIBE_ROUTER_*`
  variables. Offline work is available with `--offline-mock`.
- **Workspace not found:** run from a directory containing `.ai/`, pass
  `--root <path>`, or create a workspace with `vibe-assembly init`.
- **GPUI stack overflow on Windows:** build from Git Bash or WSL with
  `ulimit -s unlimited`; `RUST_MIN_STACK` is not sufficient.
- **Unexpected patch rejection:** the block hash or whole-file hash changed.
  Re-run `vibe-assembly blocks <file>` and retry with the fresh hash.

## License

Apache License 2.0 — see [LICENSE](LICENSE).
