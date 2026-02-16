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
ZAI_API_KEY="your-key" docker compose run --rm app "explain how quantum computer works"
```

Debug mode:

```bash
ZAI_API_KEY="your-key" docker compose run --rm app --debug "explain how quantum computer works"
```

## Development

The `dev` profile provides a development environment with volume-mounted source code.

```bash
# Shell access
docker compose --profile dev run --rm dev bash

# Build and run during development
ZAI_API_KEY="your-key" docker compose --profile dev run --rm dev cargo run -- "your prompt"
```

## Project Structure

```
Dockerfile                  # Production: builds release binary with ENTRYPOINT
.devcontainer/Dockerfile    # Development: Rust toolchain + Claude CLI
docker-compose.yml          # app (production) + dev profile (development)
src/main.rs                 # Application source
```
