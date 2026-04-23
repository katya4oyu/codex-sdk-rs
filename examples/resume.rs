use codex_sdk_rs::AppServerConfig;
use codex_sdk_rs::Codex;
use codex_sdk_rs::TurnOptions;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let thread_id = std::env::args()
        .nth(1)
        .ok_or("usage: cargo run --example resume -- <thread-id>")?;
    let codex = Codex::spawn(AppServerConfig::default()).await?;
    let thread = codex.resume_thread(thread_id).await?;
    let turn = thread
        .turn(
            "Continue from the previous conversation.",
            TurnOptions::default(),
        )
        .await?;
    let completed = turn.run().await?;
    println!("{}", completed.id);
    Ok(())
}
