use loco_rs::cli;
use migration::Migrator;
use tatu::app::App;

#[tokio::main]
async fn main() -> loco_rs::Result<()> {
    Box::pin(cli::main::<App, Migrator>()).await
}
