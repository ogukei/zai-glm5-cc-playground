# Plan: Tool Execution Elapsed Timer

## Context

After the model invokes a tool (e.g., WebSearch), there's a long silent gap (30-100+ seconds) between `[Tool: WebSearch]` and the next visible output. Trace logs confirm the NDJSON stream emits zero events during tool execution. This adds an elapsed-time counter on stderr to give visual feedback.

## Changes

**File:** `src/main.rs` (only file modified)

### 1. Imports (line 3, 5)

```rust
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};  // add AtomicBool
use std::time::{Duration, Instant};                          // add Duration
```

### 2. Helper functions (after `kill_child_and_exit`, ~line 35)

**`stop_timer(running, handle)`** — sets AtomicBool to false, joins thread, clears the timer line with `\r` + spaces + `\r`.

**`start_timer(running, handle, tool_name)`** — calls stop_timer first, then spawns a thread that:
- Polls every 200ms (not 1s) checking the stop flag — keeps join latency under 200ms
- Prints `[Tool: {name}] {secs}s` to stderr (dimmed, `\r` overwrite) once per second

### 3. State variables (after line 156)

```rust
let mut last_tool_name: Option<String> = None;
let mut tool_used_in_turn = false;
let timer_running = Arc::new(AtomicBool::new(false));
let mut timer_handle: Option<std::thread::JoinHandle<()>> = None;
```

### 4. Event handling changes

| Location | Event | Change |
|---|---|---|
| Top of loop (after line 169) | Every line | If `timer_running` is true → `stop_timer()` |
| line 271 match | `message_start` | New arm: reset `tool_used_in_turn = false`, `last_tool_name = None` |
| line 290 (tool_use) | `content_block_start` | Add `last_tool_name = Some(...)`, `tool_used_in_turn = true` |
| line 345 | `message_stop` | If `tool_used_in_turn` && `last_tool_name.is_some()` → `start_timer()` |

### 5. Post-loop cleanup (after the `for` loop)

Call `stop_timer()` to clean up if the process ends mid-execution.

### 6. README.md / CLAUDE.md

No changes needed — this is automatic behavior, not a new flag.

## Expected output

```
[Tool: WebSearch]
[Tool: WebSearch] 1s    ← appears after 1s, \r overwrites in place
[Tool: WebSearch] 2s
...
[Tool: WebSearch] 46s   ← cleared when next event arrives
[Thinking] 検索結果が...  ← continues normally
```

## Verification

```bash
docker compose build
docker compose run --rm app "アイドルマスターシンデレラガールズのニュースを検索して"
```

Confirm:
1. `[Tool: WebSearch]` appears, then elapsed counter ticks every 1s
2. Counter clears when next output starts (no leftover artifacts)
3. No timer appears for prompts without tool use (e.g., `"what is 2+2"`)
4. Ctrl-C still works during timer (signal handling unaffected)
