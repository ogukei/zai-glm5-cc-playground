use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use clap::Parser;
use colored::Colorize;
use serde_json::Value;

#[derive(Parser)]
#[command(name = "zai-glm5-cli")]
#[command(about = "Stream Claude Code output via GLM-5 with real-time display")]
struct Cli {
    /// The prompt to send
    prompt: String,
}

fn main() {
    let cli = Cli::parse();

    let api_key = std::env::var("ZAI_API_KEY").unwrap_or_else(|_| {
        eprintln!("Error: ZAI_API_KEY environment variable is required.");
        std::process::exit(1);
    });

    let mut child = Command::new("claude")
        .args([
            "-p",
            &cli.prompt,
            "--output-format",
            "stream-json",
            "--verbose",
            "--dangerously-skip-permissions",
        ])
        .env("ANTHROPIC_BASE_URL", "https://api.z.ai/api/anthropic")
        .env("ANTHROPIC_AUTH_TOKEN", &api_key)
        .env("ANTHROPIC_MODEL", "glm-5")
        .env("DISABLE_AUTOUPDATER", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap_or_else(|e| {
            eprintln!("Error: Failed to spawn claude: {}", e);
            std::process::exit(1);
        });

    let stdout = child.stdout.take().expect("failed to capture stdout");
    let reader = BufReader::new(stdout);

    let mut in_thinking = false;

    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };

        if line.is_empty() {
            continue;
        }

        let json: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };

        match json["type"].as_str() {
            Some("stream_event") => {
                let event = &json["event"];
                match event["type"].as_str() {
                    Some("content_block_start") => {
                        let block_type = event["content_block"]["type"].as_str();
                        if block_type == Some("thinking") {
                            in_thinking = true;
                            eprint!("{}", "[Thinking] ".dimmed());
                            std::io::stderr().flush().ok();
                        } else if block_type == Some("text") {
                            if in_thinking {
                                eprintln!();
                                eprintln!("{}", "---".dimmed());
                                std::io::stderr().flush().ok();
                            }
                            in_thinking = false;
                        }
                    }
                    Some("content_block_delta") => {
                        let delta = &event["delta"];
                        match delta["type"].as_str() {
                            Some("thinking_delta") => {
                                if let Some(text) = delta["thinking"].as_str() {
                                    eprint!("{}", text.dimmed());
                                    std::io::stderr().flush().ok();
                                }
                            }
                            Some("text_delta") => {
                                if let Some(text) = delta["text"].as_str() {
                                    print!("{}", text);
                                    std::io::stdout().flush().ok();
                                }
                            }
                            _ => {}
                        }
                    }
                    Some("message_stop") => {
                        println!();
                    }
                    _ => {}
                }
            }
            Some("result") => {
                if json["is_error"].as_bool() == Some(true) {
                    if let Some(result) = json["result"].as_str() {
                        eprintln!("Error: {}", result);
                        std::process::exit(1);
                    }
                }
            }
            _ => {}
        }
    }

    let status = child.wait().unwrap_or_else(|e| {
        eprintln!("Error: Failed to wait for claude: {}", e);
        std::process::exit(1);
    });

    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
}
