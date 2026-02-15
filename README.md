# zai-glm5-cli

Stream Claude Code output via z.AI GLM-5 with real-time display in Rust.

Runs `claude -p` with `stream-json` format internally, parsing the NDJSON output and displaying text in real-time. Thinking output is displayed in gray on stderr.

## Prerequisites

- Docker
- [z.AI API key](https://z.ai/model-api)

## Build

```bash
docker compose build
```

## Run

```bash
export ZAI_API_KEY="your-key"
docker compose run --rm app cargo run -- "explain how quantum computer works"
```
