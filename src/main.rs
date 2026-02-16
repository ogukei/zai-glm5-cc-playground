use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use clap::Parser;
use colored::Colorize;
use serde_json::Value;
use signal_hook::consts::{SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

#[derive(Parser)]
#[command(name = "zai-glm5-cli")]
#[command(about = "Stream Claude Code output via GLM-5 with real-time display")]
struct Cli {
    /// The prompt to send
    prompt: String,

    /// Enable debug output to stderr
    #[arg(long, default_value_t = false)]
    debug: bool,

    /// Write timestamped trace log to .workspace/trace.log
    #[arg(long, default_value_t = false)]
    trace: bool,
}

fn kill_child_and_exit(child_pid: &AtomicU32) -> ! {
    let raw_pid = child_pid.load(Ordering::Relaxed);
    if raw_pid != 0 {
        unsafe { libc::kill(raw_pid as i32, libc::SIGKILL); }
    }
    unsafe { libc::_exit(130); }
}

fn stop_timer(
    running: &AtomicBool,
    handle: &mut Option<std::thread::JoinHandle<()>>,
) {
    running.store(false, Ordering::Relaxed);
    if let Some(h) = handle.take() {
        h.join().ok();
    }
    eprint!("\r{}\r", " ".repeat(50));
    std::io::stderr().flush().ok();
}

fn start_timer(
    running: &Arc<AtomicBool>,
    handle: &mut Option<std::thread::JoinHandle<()>>,
    tool_name: &str,
) {
    stop_timer(running, handle);
    running.store(true, Ordering::Relaxed);
    let flag = Arc::clone(running);
    let name = tool_name.to_string();
    *handle = Some(std::thread::spawn(move || {
        let start = Instant::now();
        // Print 0s immediately
        eprint!("\r{}", format!("[{}] 0s", name).dimmed());
        std::io::stderr().flush().ok();
        let mut last_printed = 0;
        loop {
            std::thread::sleep(Duration::from_millis(200));
            if !flag.load(Ordering::Relaxed) {
                break;
            }
            let secs = start.elapsed().as_secs();
            if secs > last_printed {
                last_printed = secs;
                let msg = format!("[{}] {}s", name, secs);
                eprint!("\r{}", msg.dimmed());
                std::io::stderr().flush().ok();
            }
        }
    }));
}

fn main() {
    let cli = Cli::parse();
    let debug = cli.debug;

    // Signal handling for graceful shutdown (critical for PID 1 in Docker)
    let child_pid: Arc<AtomicU32> = Arc::new(AtomicU32::new(0));

    {
        let pid = Arc::clone(&child_pid);
        let mut signals = Signals::new([SIGINT, SIGTERM])
            .expect("Failed to register signal handlers");
        std::thread::spawn(move || {
            if signals.forever().next().is_some() {
                kill_child_and_exit(&pid);
            }
        });
    }

    let api_key = match std::env::var("ZAI_API_KEY") {
        Ok(key) if !key.is_empty() => key,
        _ => {
            eprintln!("Error: ZAI_API_KEY environment variable is required.");
            std::process::exit(1);
        }
    };

    let trace = cli.trace;
    let mut trace_file = if trace {
        let path = std::path::Path::new("trace.log");
        Some(std::fs::File::create(path).unwrap_or_else(|e| {
            eprintln!("Error: Failed to create trace.log: {}", e);
            std::process::exit(1);
        }))
    } else {
        None
    };
    let t0 = Instant::now();

    if debug {
        eprintln!("[DEBUG] ZAI_API_KEY length: {}", api_key.len());
        eprintln!("[DEBUG] Spawning claude with args: -p {:?} --output-format stream-json --verbose --dangerously-skip-permissions", cli.prompt);
    }

    let mut child = Command::new("claude")
        .args([
            "-p",
            &cli.prompt,
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            "--dangerously-skip-permissions",
            "--max-thinking-tokens",
            "31999",
        ])
        .env("ANTHROPIC_BASE_URL", "https://api.z.ai/api/anthropic")
        .env("ANTHROPIC_AUTH_TOKEN", &api_key)
        .env("ANTHROPIC_MODEL", "glm-5")
        .env("DISABLE_AUTOUPDATER", "1")
        .env("API_TIMEOUT_MS", "3000000")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| {
            eprintln!("Error: Failed to spawn claude: {}", e);
            std::process::exit(1);
        });

    child_pid.store(child.id(), Ordering::Relaxed);

    // Monitor stdin for closure (handles Docker Compose detach on Ctrl-C)
    if unsafe { libc::isatty(libc::STDIN_FILENO) } != 0 {
        let pid = Arc::clone(&child_pid);
        std::thread::spawn(move || {
            let mut buf = [0u8; 256];
            loop {
                match std::io::stdin().read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => continue,
                }
            }
            kill_child_and_exit(&pid);
        });
    }

    let stdout = child.stdout.take().expect("failed to capture stdout");
    let stderr = child.stderr.take().expect("failed to capture stderr");

    // Spawn a thread to read stderr and forward/display it
    let debug_stderr = debug;
    let stderr_thread = std::thread::spawn(move || {
        let reader = BufReader::new(stderr);
        let mut stderr_output = String::new();
        for line in reader.lines() {
            match line {
                Ok(l) => {
                    if debug_stderr {
                        eprintln!("[DEBUG][claude stderr] {}", l);
                    }
                    stderr_output.push_str(&l);
                    stderr_output.push('\n');
                }
                Err(e) => {
                    if debug_stderr {
                        eprintln!("[DEBUG][claude stderr read error] {}", e);
                    }
                    break;
                }
            }
        }
        stderr_output
    });

    let reader = BufReader::new(stdout);
    let mut in_thinking = false;
    let mut in_tool = false;
    let mut has_streamed = false;
    let mut line_count = 0;
    let mut parsed_count = 0;
    let mut last_tool_name: Option<String> = None;
    let mut tool_used_in_turn = false;
    let timer_running = Arc::new(AtomicBool::new(false));
    let mut timer_handle: Option<std::thread::JoinHandle<()>> = None;

    // Show elapsed timer while waiting for first model response
    start_timer(&timer_running, &mut timer_handle, "Waiting");

    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(e) => {
                if debug {
                    eprintln!("[DEBUG] stdout read error: {}", e);
                }
                break;
            }
        };

        line_count += 1;

        let elapsed = t0.elapsed();

        if line.is_empty() {
            continue;
        }

        // Write timestamped trace entry
        if let Some(ref mut f) = trace_file {
            let secs = elapsed.as_secs();
            let micros = elapsed.subsec_micros();
            // Extract event type and delta type for concise log
            let json_peek: Option<Value> = serde_json::from_str(&line).ok();
            let tag = match json_peek.as_ref().and_then(|v| v["type"].as_str()) {
                Some("stream_event") => {
                    let inner = json_peek.as_ref()
                        .and_then(|v| v["event"]["type"].as_str())
                        .unwrap_or("?");
                    let detail = match inner {
                        "content_block_start" => {
                            let bt = json_peek.as_ref()
                                .and_then(|v| v["event"]["content_block"]["type"].as_str())
                                .unwrap_or("?");
                            format!("content_block_start:{}", bt)
                        }
                        "content_block_delta" => {
                            let dt = json_peek.as_ref()
                                .and_then(|v| v["event"]["delta"]["type"].as_str())
                                .unwrap_or("?");
                            let snippet = match dt {
                                "thinking_delta" => {
                                    let t = json_peek.as_ref()
                                        .and_then(|v| v["event"]["delta"]["thinking"].as_str())
                                        .unwrap_or("");
                                    let trunc: String = t.chars().take(60).collect();
                                    format!(" {:?}", trunc)
                                }
                                "text_delta" => {
                                    let t = json_peek.as_ref()
                                        .and_then(|v| v["event"]["delta"]["text"].as_str())
                                        .unwrap_or("");
                                    let trunc: String = t.chars().take(60).collect();
                                    format!(" {:?}", trunc)
                                }
                                _ => String::new(),
                            };
                            format!("content_block_delta:{}{}", dt, snippet)
                        }
                        _ => inner.to_string(),
                    };
                    format!("stream_event/{}", detail)
                }
                Some(t) => t.to_string(),
                None => "parse_error".to_string(),
            };
            writeln!(f, "[{:>4}.{:06}] line={:<5} len={:<6} {}", secs, micros, line_count, line.len(), tag).ok();
        }

        if debug {
            // Truncate long lines for readability
            let display = if line.len() > 200 {
                format!("{}...({}B)", &line[..200], line.len())
            } else {
                line.clone()
            };
            eprintln!("[DEBUG][line {}] {}", line_count, display);
        }

        let json: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                if debug {
                    eprintln!("[DEBUG] JSON parse error at line {}: {}", line_count, e);
                    let snippet = if line.len() > 100 { &line[..100] } else { &line };
                    eprintln!("[DEBUG] Raw line: {:?}", snippet);
                }
                continue;
            }
        };

        parsed_count += 1;
        let event_type = json["type"].as_str().unwrap_or("(none)");

        if debug {
            eprintln!("[DEBUG] Event type: {}", event_type);
        }

        match event_type {
            "system" => {
                if debug {
                    let subtype = json["subtype"].as_str().unwrap_or("(none)");
                    eprintln!("[DEBUG] System event: subtype={}", subtype);
                }
            }
            "stream_event" => {
                let event = &json["event"];
                let inner_type = event["type"].as_str().unwrap_or("(none)");

                if debug {
                    eprintln!("[DEBUG] Stream event inner type: {}", inner_type);
                }

                match inner_type {
                    "message_start" => {
                        // Stop elapsed timer — new model response is starting
                        if timer_running.load(Ordering::Relaxed) {
                            stop_timer(&timer_running, &mut timer_handle);
                        }
                        tool_used_in_turn = false;
                        last_tool_name = None;
                    }
                    "content_block_start" => {
                        let block_type = event["content_block"]["type"].as_str();
                        if debug {
                            eprintln!("[DEBUG] content_block_start: block_type={:?}", block_type);
                        }
                        if block_type == Some("thinking") {
                            in_thinking = true;
                            in_tool = false;
                            eprint!("{}", "[Thinking] ".dimmed());
                            std::io::stderr().flush().ok();
                        } else if block_type == Some("tool_use") {
                            let tool_name = event["content_block"]["name"]
                                .as_str().unwrap_or("unknown");
                            if in_thinking {
                                eprintln!();
                                eprintln!("{}", "---".dimmed());
                            }
                            in_thinking = false;
                            in_tool = true;
                            last_tool_name = Some(tool_name.to_string());
                            tool_used_in_turn = true;
                            eprintln!();
                            eprint!("{}", format!("[Tool: {}] ", tool_name).dimmed());
                            std::io::stderr().flush().ok();
                        } else if block_type == Some("text") {
                            if in_thinking {
                                eprintln!();
                                eprintln!("{}", "---".dimmed());
                            }
                            if in_tool {
                                eprintln!();
                            }
                            in_thinking = false;
                            in_tool = false;
                        }
                    }
                    "content_block_delta" => {
                        let delta = &event["delta"];
                        let delta_type = delta["type"].as_str().unwrap_or("(none)");
                        match delta_type {
                            "thinking_delta" => {
                                if let Some(text) = delta["thinking"].as_str() {
                                    has_streamed = true;
                                    eprint!("{}", text.dimmed());
                                    std::io::stderr().flush().ok();
                                }
                            }
                            "text_delta" => {
                                if let Some(text) = delta["text"].as_str() {
                                    has_streamed = true;
                                    print!("{}", text);
                                    std::io::stdout().flush().ok();
                                }
                            }
                            "input_json_delta" => {
                                if debug {
                                    if let Some(json_fragment) = delta["partial_json"].as_str() {
                                        eprint!("{}", json_fragment.dimmed());
                                        std::io::stderr().flush().ok();
                                    }
                                }
                            }
                            _ => {
                                if debug {
                                    eprintln!("[DEBUG] Unknown delta type: {}", delta_type);
                                }
                            }
                        }
                    }
                    "content_block_stop" => {
                        if in_tool {
                            eprintln!();
                            in_tool = false;
                        }
                    }
                    "message_stop" => {
                        println!();
                        if tool_used_in_turn {
                            if let Some(ref name) = last_tool_name {
                                start_timer(&timer_running, &mut timer_handle, &format!("Tool: {}", name));
                            }
                        }
                    }
                    _ => {
                        if debug {
                            eprintln!("[DEBUG] Unhandled stream event: {}", inner_type);
                        }
                    }
                }
            }
            "assistant" => {
                if debug {
                    eprintln!("[DEBUG] Assistant message received (has_streamed={})", has_streamed);
                }
                // Only print from assistant message if we didn't get streaming deltas
                if !has_streamed {
                    if let Some(content) = json["message"]["content"].as_array() {
                        for block in content {
                            match block["type"].as_str() {
                                Some("thinking") => {
                                    if let Some(text) = block["thinking"].as_str() {
                                        eprint!("{}", "[Thinking] ".dimmed());
                                        eprint!("{}", text.dimmed());
                                        eprintln!();
                                        eprintln!("{}", "---".dimmed());
                                        std::io::stderr().flush().ok();
                                    }
                                }
                                Some("text") => {
                                    if let Some(text) = block["text"].as_str() {
                                        println!("{}", text);
                                        std::io::stdout().flush().ok();
                                    }
                                }
                                Some("tool_use") => {
                                    let tool_name = block["name"]
                                        .as_str().unwrap_or("unknown");
                                    eprintln!("{}", format!("[Tool: {}]", tool_name).dimmed());
                                    std::io::stderr().flush().ok();
                                }
                                _ => {
                                    if debug {
                                        eprintln!("[DEBUG] Unknown content block type: {:?}", block["type"]);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            "result" => {
                let is_error = json["is_error"].as_bool() == Some(true);
                if debug {
                    let subtype = json["subtype"].as_str().unwrap_or("(none)");
                    eprintln!("[DEBUG] Result: subtype={}, is_error={}", subtype, is_error);
                }
                if is_error {
                    if let Some(result) = json["result"].as_str() {
                        eprintln!("Error: {}", result);
                        std::process::exit(1);
                    }
                }
            }
            _ => {
                if debug {
                    eprintln!("[DEBUG] Unknown top-level type: {}", event_type);
                }
            }
        }
    }

    // Clean up timer if still running after loop ends
    stop_timer(&timer_running, &mut timer_handle);

    if debug {
        eprintln!("[DEBUG] Finished reading stdout. Lines: {}, Parsed: {}", line_count, parsed_count);
    }

    let stderr_output = stderr_thread.join().unwrap_or_default();

    let status = child.wait().unwrap_or_else(|e| {
        eprintln!("Error: Failed to wait for claude: {}", e);
        std::process::exit(1);
    });

    if debug {
        eprintln!("[DEBUG] claude exit code: {:?}", status.code());
    }

    if !status.success() {
        if !stderr_output.is_empty() {
            eprintln!("{}", stderr_output);
        }
        std::process::exit(status.code().unwrap_or(1));
    }
}
