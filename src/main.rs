use async_openai::{Client, config::OpenAIConfig};
use clap::Parser;
use serde_json::{Value, json};
use std::{
    env,
    process::{self, Command},
};
mod tools;

#[derive(Parser)]
#[command(author, version, about)]
struct Args {
    #[arg(short = 'p', long)]
    prompt: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    let base_url = env::var("OPENROUTER_BASE_URL")
        .unwrap_or_else(|_| "https://openrouter.ai/api/v1".to_string());

    let api_key = env::var("OPENROUTER_API_KEY").unwrap_or_else(|_| {
        eprintln!("OPENROUTER_API_KEY is not set");
        process::exit(1);
    });

    let config = OpenAIConfig::new()
        .with_api_base(base_url)
        .with_api_key(api_key);

    let client = Client::with_config(config);

    let mut messages: Vec<Value> = vec![json!({
        "role": "user",
        "content": args.prompt
    })];

    loop {
        #[allow(unused_variables)]
        let response: Value = client
            .chat()
            .create_byot(json!({
                "model": "anthropic/claude-haiku-4.5",
                "messages": messages,
                "tools": [*tools::READ, *tools::WRITE, *tools::BASH],
            }))
            .await?;

        let message = &response["choices"][0]["message"];

        if let Some(tool_calls) = message["tool_calls"].as_array() {
            let tool_call = &tool_calls[0];
            let args: Value =
                serde_json::from_str(tool_call["function"]["arguments"].as_str().unwrap())?;
            let result: String;

            match tool_call["function"]["name"].as_str().unwrap() {
                "Read" => {
                    let file_path = args["file_path"].as_str().unwrap();
                    result = std::fs::read_to_string(file_path)?;
                }
                "Write" => {
                    let file_path = args["file_path"].as_str().unwrap();
                    let contents = args["content"].as_str().unwrap();
                    let _ = std::fs::write(file_path, contents);
                    result = contents.to_string();
                }
                "Bash" => {
                    let command = args["command"].as_str().unwrap();
                    let output = Command::new("sh").arg("-c").arg(command).output().unwrap();
                    // let program = args["command"].as_str().unwrap();
                    // let args: Vec<&str> = program.split_whitespace().skip(1).collect();
                    // let output = Command::new(program)
                    //     .args(args)
                    //     .output()
                    //     .expect("Failed to execute process");
                    result = String::from_utf8_lossy(&output.stdout).to_string()
                }
                _ => todo!(),
            }
            messages.push(json!({
                "role": "assistant",
                "content": message["content"],
                "tool_calls": tool_calls,
            }));
            messages.push(json!({
                "role": "tool",
                "tool_call_id": tool_call["id"],
                "content": result,
            }));
        } else if let Some(content) = message["content"].as_str() {
            println!("{}", content);
            break;
        }
    }

    Ok(())
}
