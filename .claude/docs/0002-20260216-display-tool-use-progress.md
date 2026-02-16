# Display tool use progress in streaming output

## Context

When Claude Code uses tools (Write, Bash, Read, etc.), the progress is invisible. The user only sees the final text response. The stream-json format emits tool use events that the code currently ignores.

## Event flow for tool use

```
content_block_start  → type: "tool_use", name: "Write"
content_block_delta  → type: "input_json_delta", partial_json fragments
content_block_stop   → tool parameters complete
```

Current code only handles `thinking` and `text` block types in `content_block_start`, and only `thinking_delta` and `text_delta` in `content_block_delta`. Tool events fall through silently.

## Changes to `src/main.rs`

### 1. Add state variable for tracking current tool name

After existing `in_thinking` / `has_streamed` variables (~line 133):

```rust
let mut current_tool: Option<String> = None;
```

### 2. Handle `tool_use` in `content_block_start`

When `block_type == Some("tool_use")`, extract the tool name from `event["content_block"]["name"]` and print it to stderr:

```
[Tool: Write]
```

Set `current_tool = Some(name)` and `in_thinking = false`.

### 3. Handle `input_json_delta` in `content_block_delta`

Accumulate `partial_json` fragments. Don't print raw JSON fragments (they're ugly partial strings). Instead, optionally show in debug mode.

### 4. Handle `content_block_stop`

Clear `current_tool` when the tool use block ends. Print a newline if needed.

### 5. Handle tool results in `assistant` message

The `assistant` message may contain `tool_result` content blocks after tool execution. Display a summary (e.g., tool name + status).

## Files to modify

| File | Change |
|------|--------|
| `src/main.rs` | Add tool_use handling in content_block_start, input_json_delta handling, content_block_stop handling |

## Verification

```bash
docker compose build
docker compose run --rm app "create a simple hello.html file"
# Should show: [Tool: Write] or similar progress before the final text
```
