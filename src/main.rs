use anyhow::Result;
use byjens_shop::app::bootstrap;

#[tokio::main]
async fn main() -> Result<()> {
    bootstrap::run().await
}
