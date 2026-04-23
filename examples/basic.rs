use codex_sdk_rs::AppServerConfig;
use codex_sdk_rs::Codex;
use codex_sdk_rs::ThreadOptions;
use codex_sdk_rs::TurnOptions;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let codex = Codex::spawn(AppServerConfig::default()).await?;
    let thread = codex.start_thread(ThreadOptions::default()).await?;
    let result = thread
        .run(
            "Summarize the current repository in one sentence.",
            TurnOptions::default(),
        )
        .await?;
    println!("{:?}", result.final_response);
    Ok(())
}
