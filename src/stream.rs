use std::io::Write;

use crate::api;
use colored::Colorize;
use futures::StreamExt;
use reqwest::Client;
use reqwest_eventsource::{Event, RequestBuilderExt};

enum CurrentBlock {
    None,
    Thinking,
    Text,
}

pub async fn run_streaming(
    api_key: &str,
    prompt: &str,
    budget_tokens: u32,
    max_tokens: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new();
    let request = api::build_request(&client, api_key, prompt, budget_tokens, max_tokens);

    let mut es = request.eventsource()?;
    let mut current_block = CurrentBlock::None;

    while let Some(event) = es.next().await {
        match event {
            Ok(Event::Open) => {}
            Ok(Event::Message(msg)) => {
                let sse_event: api::SseEvent = serde_json::from_str(&msg.data)?;
                match sse_event {
                    api::SseEvent::ContentBlockStart { content_block, .. } => {
                        match content_block {
                            api::ContentBlock::Thinking { .. } => {
                                current_block = CurrentBlock::Thinking;
                                eprint!("{}", "[Thinking] ".dimmed());
                                std::io::stderr().flush().ok();
                            }
                            api::ContentBlock::Text { .. } => {
                                if matches!(current_block, CurrentBlock::Thinking) {
                                    eprintln!();
                                    eprintln!("{}", "---".dimmed());
                                    std::io::stderr().flush().ok();
                                }
                                current_block = CurrentBlock::Text;
                            }
                        }
                    }
                    api::SseEvent::ContentBlockDelta { delta, .. } => match delta {
                        api::Delta::ThinkingDelta { thinking } => {
                            eprint!("{}", thinking.dimmed());
                            std::io::stderr().flush().ok();
                        }
                        api::Delta::TextDelta { text } => {
                            print!("{}", text);
                            std::io::stdout().flush().ok();
                        }
                        api::Delta::SignatureDelta { .. } => {}
                    },
                    api::SseEvent::ContentBlockStop { .. } => {}
                    api::SseEvent::MessageStop => {
                        println!();
                        es.close();
                    }
                    api::SseEvent::Error { error } => {
                        es.close();
                        return Err(
                            format!("API error ({}): {}", error.error_type, error.message).into(),
                        );
                    }
                    _ => {}
                }
            }
            Err(reqwest_eventsource::Error::StreamEnded) => {
                break;
            }
            Err(err) => {
                return Err(format!("Stream error: {}", err).into());
            }
        }
    }

    Ok(())
}
