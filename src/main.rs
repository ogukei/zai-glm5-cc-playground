mod api;
mod stream;

use clap::Parser;
use std::process;

#[derive(Parser)]
#[command(name = "zai-glm5-cli")]
#[command(about = "CLI for z.AI GLM-5 with streaming thinking support")]
struct Cli {
    /// The prompt to send to GLM-5
    prompt: String,

    /// Thinking budget in tokens
    #[arg(short, long, default_value_t = 16000)]
    budget: u32,

    /// Max output tokens
    #[arg(short, long, default_value_t = 20000)]
    max_tokens: u32,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    let api_key = std::env::var("ZAI_API_KEY").unwrap_or_else(|_| {
        eprintln!("Error: ZAI_API_KEY environment variable is required.");
        process::exit(1);
    });

    if let Err(e) = stream::run_streaming(&api_key, &cli.prompt, cli.budget, cli.max_tokens).await
    {
        eprintln!("Error: {}", e);
        process::exit(1);
    }
}
