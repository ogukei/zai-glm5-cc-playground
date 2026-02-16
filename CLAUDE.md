# CLAUDE.md

## Project Overview

Rust CLI that wraps Claude Code CLI (`claude -p`) to stream GLM-5 model responses via z.AI API. Single source file (`src/main.rs`).

## Build & Run

```bash
docker compose build
ZAI_API_KEY="your-key" docker compose run --rm app "prompt"
```

## Development

```bash
docker compose --profile dev run --rm dev bash
docker compose --profile dev run --rm dev cargo check
```

## Architecture

- Spawns `claude` CLI as subprocess with `--output-format stream-json`
- Parses NDJSON lines: `system`, `stream_event`, `assistant`, `result`
- Streams thinking to stderr (dimmed), text to stdout
- Signal handling (SIGINT/SIGTERM) + stdin EOF monitor for Ctrl-C in Docker
- `Dockerfile` for production (COPY + build + ENTRYPOINT), `.devcontainer/Dockerfile` for development

## Key Dependencies

- `clap` (CLI args), `serde_json` (NDJSON parsing), `colored` (terminal colors)
- `signal-hook` + `libc` (signal handling for Docker PID 1)
