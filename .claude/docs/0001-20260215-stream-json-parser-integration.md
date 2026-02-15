# Integrate Claude Code stream-json parser into the project

## Context
Create a Rust binary that parses NDJSON output from `claude -p --output-format stream-json --verbose` and displays it in real-time streaming. Run via Docker Compose: `docker compose run --rm app stream-claude "prompt"`.

NDJSON event structure discovered from testing:
- `{"type":"system","subtype":"init",...}` - Session initialization
- `{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"..."}}}` - Text stream
- `{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"..."}}}` - Thinking (if present)
- `{"type":"result","subtype":"success",...}` - Completion

## Changes

### 1. Add new binary to `Cargo.toml`
```toml
[[bin]]
name = "stream-claude"
path = "src/bin/stream_claude.rs"
```

### 2. Create `src/bin/stream_claude.rs`
- Accept prompt via CLI (clap)
- Spawn `claude -p <prompt> --output-format stream-json --verbose --dangerously-skip-permissions` as subprocess
- Read stdout line-by-line (BufReader)
- Parse each line as JSON and handle by event type:
  - `text_delta` -> real-time output to stdout
  - `thinking_delta` -> real-time output to stderr in gray
  - `result` -> exit
- Set environment variables `ANTHROPIC_BASE_URL`, `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_MODEL` from Rust side (not entrypoint.sh)

### 3. Update `.devcontainer/Dockerfile`
- Install Claude Code CLI (`curl -fsSL https://claude.ai/install.sh | bash`)
- Add to PATH

### 4. Update `docker-compose.yml`
- Add `ZAI_API_KEY` environment variable (already present)
- Add additional environment variables as needed

## Target files
- `Cargo.toml` - Add binary
- `src/bin/stream_claude.rs` - New file (main logic)
- `.devcontainer/Dockerfile` - Add Claude CLI installation
- `docker-compose.yml` - Add environment variables (as needed)

## Verification
```bash
docker compose build
docker compose run --rm -e ZAI_API_KEY="$ZAI_API_KEY" app stream-claude "explain how quantum computer works"
```
Confirm that text streams to stdout in real-time.
