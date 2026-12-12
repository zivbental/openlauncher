use anyhow::Result;
use openlauncher_index_api::{IndexState, serve};
use std::net::SocketAddr;
use std::path::PathBuf;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "openlauncher_index_api=info,tower_http=info".into()),
        )
        .init();

    let bind: SocketAddr = std::env::var("OPENLAUNCHER_INDEX_BIND")
        .unwrap_or_else(|_| "127.0.0.1:8080".to_string())
        .parse()?;
    let db_path = PathBuf::from(
        std::env::var("OPENLAUNCHER_INDEX_DB")
            .unwrap_or_else(|_| ".openlauncher-dev/index.db".to_string()),
    );
    let webseed_dir = PathBuf::from(
        std::env::var("OPENLAUNCHER_WEBSEED_DIR")
            .unwrap_or_else(|_| ".openlauncher-dev/webseed".to_string()),
    );
    let public_base = std::env::var("OPENLAUNCHER_PUBLIC_BASE_URL")
        .unwrap_or_else(|_| format!("http://{bind}"));

    let state = IndexState::open(db_path, webseed_dir, public_base)?;
    let (addr, _handle) = serve(state, bind).await?;
    tracing::info!("OpenLauncher Index API listening on http://{addr}");
    tokio::signal::ctrl_c().await?;
    Ok(())
}
