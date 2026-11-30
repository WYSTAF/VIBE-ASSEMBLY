The model release: bring your own providers, per-model thinking control, and workspaces — still zero-cloud, still pure Rust, no new dependencies. 398 tests passing.

## Highlights

- **Add Provider** — Add any OpenAI-compatible provider right from the model menu. Ten provider presets (OpenAI, Anthropic, DeepSeek, OpenRouter, Google Gemini, xAI, Mistral, Groq, Ollama, LM Studio), three router presets (Vibe Router, 9Router, OmniRoute), and local sources (Vibe Local, Unsloth Studio). One form, a masked API key that never renders or logs, and the thinking levels each model declares.
- **Anthropic, natively** — A segmented OpenAI/Anthropic protocol toggle with smart detection that never overrides a manual choice: Anthropic providers speak the native Messages wire, and https providers go live on Windows.
- **Model discovery** — Saved providers are asked what they actually serve. LM Studio, Ollama, Vibe Local, Unsloth Studio, and any custom endpoint list their real models in the menu instead of a single hand-typed id.
- **Per-model thinking slider** — A stepped slider with an Auto orb and a new **Minimal** effort level. The ladder a model shows is the ladder it actually supports — from the built-in per-model table, your provider's declared levels, or Vibe Router's advertised `effort_levels` and combo membership.
- **Workspaces + Quick Tasks** — Project containers with folders, a colour, and an optional bounded file index; chats outside a workspace are quick tasks. Switching workspaces retargets the checkout and dissolves through a pixel dot-dissolve in the workspace's colour (skipped under reduced motion), and the status bar names the workspace folder.
- **Real brand icons everywhere** — Every preset now carries its real mark, including the full-colour 9Router and OmniRoute app icons.
- **Computer Use, Phases 3–4 (foundation)** — The action protocol and safety policy core are in, dry-run only: nothing touches the OS yet.
- **Agent** — The fifth planner mode (formerly Hermes) is renamed to Agent. Existing combos, knowledge files, and saved data keyed by the old name keep working.
- **Windows polish** — The desktop no longer opens a console window alongside the app, the Liquid Glass nav sits flush with a context ring that opens on hover, and a spacing pass fixed chat rows touching in the rail.

## Asset naming

Release files follow a new scheme from this release: `vibe-assembly-<platform>-<arch>` for the desktop and `vibe-assembly-cli-<platform>-<arch>` for the CLI, plus one checksum file covering every asset.

Note the flip: in earlier releases the bare `vibe-assembly.exe` was the CLI and the desktop carried a `-desktop` suffix. From v2.7.0 the bare name belongs to the desktop app — **Vibe Assembly** — and the CLI is the file with `-cli-` in its name.

- `vibe-assembly-windows-x64.exe` — Vibe Assembly (desktop, Windows)
- `vibe-assembly-cli-windows-x64.exe` — Vibe Assembly CLI (Windows)
- `vibe-assembly-cli-linux-x64` — Vibe Assembly CLI (Linux)
- `vibe-assembly-v2.7.0-SHA256SUMS.txt` — SHA-256 checksums for all of the above
