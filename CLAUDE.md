# CLAUDE.md

## Project Overview

Rust CLI that wraps Claude Code CLI (`claude -p`) to stream GLM-5 model responses via z.AI API. Single source file (`src/main.rs`).

## Build & Run

```bash
export ZAI_API_KEY="your-key"
docker compose build
docker compose run --rm app "prompt"
```

## Development

```bash
docker compose --profile dev run --rm dev bash
docker compose --profile dev run --rm dev cargo check
```

## Architecture

- Spawns `claude` CLI as subprocess with `--output-format stream-json`
- Parses NDJSON lines: `system`, `stream_event`, `assistant`, `result`
- Streams thinking to stderr (dimmed), tool use progress to stderr (dimmed), text to stdout
- Elapsed timer on stderr during tool execution (auto, no flag needed)
- `--trace` flag writes timestamped NDJSON event log to `trace.log` (microsecond precision)
- Signal handling (SIGINT/SIGTERM) + stdin EOF monitor for Ctrl-C in Docker
- Binary built at `/workspace`, working directory at `/home/vscode/workspace`
- `.workspace/` on host is mounted for persistent file storage (gitignored)
- `Dockerfile` for production, `.devcontainer/Dockerfile` for development
- Docker Compose profiles: default = production, `--profile dev` = development

## Key Dependencies

- `clap` (CLI args), `serde_json` (NDJSON parsing), `colored` (terminal colors)
- `signal-hook` + `libc` (signal handling for Docker PID 1)

## Workflow

- Copy plan files to `.claude/docs/` before committing (naming: `NNNN-YYYYMMDD-title.md`)

## Design Docs

- `.claude/docs/0001-20260215-stream-json-parser-integration.md` — Initial stream-json parser design
- `.claude/docs/0002-20260216-display-tool-use-progress.md` — Tool use progress display
- `.claude/docs/0003-20260217-tool-execution-elapsed-timer.md` — Tool execution elapsed timer
