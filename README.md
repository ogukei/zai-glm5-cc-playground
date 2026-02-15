# zai-glm5-cli

z.AI GLM-5 Streaming Thinking CLI in Rust.

## Prerequisites

- Docker
- [z.AI API key](https://z.ai/model-api)

## Build

```bash
docker compose build
```

## Usage

```bash
export ZAI_API_KEY="your-key"
docker compose run --rm app cargo run -- "explain how quantum computer works"
```

### Options

```bash
# Custom thinking budget (default: 16000)
docker compose run --rm app cargo run -- --budget 8000 "your prompt"

# Custom max output tokens (default: 20000)
docker compose run --rm app cargo run -- --max-tokens 30000 "your prompt"
```

Thinking output is displayed in gray on stderr. Text output goes to stdout.
