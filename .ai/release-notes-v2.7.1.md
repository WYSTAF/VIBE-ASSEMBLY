The polish release: the new brand icon ships, a fresh start passes its own health check, Windows stays window-quiet, and Workspaces learn to search and open their own files — still zero-cloud, still pure Rust, no new dependencies. 411 tests passing.

## Highlights

- **New brand icon** — The redrawn Vibe Assembly mark is now the app icon everywhere it ships: the square brand-yellow icon in the app's headers and the regenerated Windows executable icon (all ten sizes) carry the new artwork, and the wide mark is embedded for the surfaces that will render it.
- **A fresh start that passes its own checkup** — `vibe-assembly init` now seeds the ticket contract and the project configuration alongside the volatile state files, so a brand-new workspace passes `vibe-assembly doctor` with every check green instead of reporting two core files missing. `reset` still restores volatile state only and never touches the seeded files.
- **No more console flashes on Windows** — Every non-interactive child process the app spawns — git probes and diffs, `cargo check`, the harness's verification commands — now runs without allocating a console window, through one shared helper. Captured output behaves exactly as before, and the command-line tool is untouched.
- **Workspace files, searchable and openable** — While a workspace is active, the command sheet (Ctrl+K) searches the workspace's indexed files instead of the built-in list, and the Editor drawer opens the real file from disk: a read-only excerpt with an outline of its hash-anchored blocks — the same FNV-1a block hashes the repo map and the workbench use. The editor's tab strip lists the workspace's files, switching workspaces swaps the file set cleanly, quick tasks keep the built-in results, and a workspace whose folder has been deleted from disk says so in the rail instead of reporting zero files.

## Asset naming

Release files follow the scheme introduced in v2.7.0: `vibe-assembly-<platform>-<arch>` for the desktop and `vibe-assembly-cli-<platform>-<arch>` for the CLI, plus one checksum file covering every asset.

- `vibe-assembly-windows-x64.exe` — Vibe Assembly (desktop, Windows)
- `vibe-assembly-cli-windows-x64.exe` — Vibe Assembly CLI (Windows)
- `vibe-assembly-cli-linux-x64` — Vibe Assembly CLI (Linux)
- `vibe-assembly-v2.7.1-SHA256SUMS.txt` — SHA-256 checksums for all of the above
