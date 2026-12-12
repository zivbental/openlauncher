use anyhow::Result;
use clap::{Parser, Subcommand};
use openlauncher_cli::{
    DEFAULT_INDEX_URL, default_data_dir, default_key_path, download_to_dir, init_workspace,
    mcp::run_mcp_stdio, pack_workspace, publish_workspace,
};
use openlauncher_daemon::{DaemonHandle, serve_daemon_http};
use openlauncher_p2p::{P2pMode, P2pNode};
use openlauncher_protocol::{SwarmAnnounceRequest, SwarmAnnounceResponse};
use openlauncher_runtime::inspect_workspace;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Parser)]
#[command(
    name = "openlauncher",
    version,
    about = "OpenLauncher CLI & AI Agent MCP publisher for peer-to-peer game distribution"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Inspect a build directory and detect engine/targets
    Inspect {
        #[arg(default_value = ".")]
        dir: PathBuf,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        game_id: Option<String>,
        #[arg(long)]
        name: Option<String>,
    },
    /// Generate openlauncher.toml and publisher signing keypair
    Init {
        #[arg(default_value = ".")]
        dir: PathBuf,
        #[arg(long)]
        game_id: Option<String>,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        key: Option<PathBuf>,
    },
    /// Chunk build files with FastCDC + BLAKE3 and sign ReleaseManifest
    Pack {
        #[arg(default_value = ".")]
        dir: PathBuf,
        #[arg(long)]
        key: Option<PathBuf>,
    },
    /// Pack, sign, register on index-api, and optionally seed via P2P
    Publish {
        #[arg(default_value = ".")]
        dir: PathBuf,
        #[arg(long, env = "OPENLAUNCHER_INDEX_URL", default_value = DEFAULT_INDEX_URL)]
        index_url: String,
        #[arg(long)]
        key: Option<PathBuf>,
        #[arg(long)]
        upload_webseed: bool,
        #[arg(long)]
        seed: bool,
        #[arg(long)]
        local_minimal: bool,
        #[arg(long)]
        data_dir: Option<PathBuf>,
    },
    /// Keep seeding a packed workspace on the P2P swarm
    Seed {
        #[arg(default_value = ".")]
        dir: PathBuf,
        #[arg(long, env = "OPENLAUNCHER_INDEX_URL", default_value = DEFAULT_INDEX_URL)]
        index_url: String,
        #[arg(long)]
        key: Option<PathBuf>,
        #[arg(long)]
        local_minimal: bool,
        #[arg(long)]
        data_dir: Option<PathBuf>,
    },
    /// Download and verify a game directly to an output directory
    Download {
        game_id: String,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, env = "OPENLAUNCHER_INDEX_URL", default_value = DEFAULT_INDEX_URL)]
        index_url: String,
        #[arg(long)]
        local_minimal: bool,
        #[arg(long)]
        data_dir: Option<PathBuf>,
    },
    /// Run the local OpenLauncher P2P & runtime HTTP daemon
    Daemon {
        #[arg(long, default_value = "127.0.0.1:45820")]
        bind: SocketAddr,
        #[arg(long, env = "OPENLAUNCHER_INDEX_URL", default_value = DEFAULT_INDEX_URL)]
        index_url: String,
        #[arg(long)]
        data_dir: Option<PathBuf>,
        #[arg(long)]
        local_minimal: bool,
    },
    /// Start the Model Context Protocol (MCP) stdio server for AI deployment agents
    Mcp {
        #[arg(long)]
        local_minimal: bool,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    if std::env::args_os().len() == 1
        && let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let desktop_name = if cfg!(windows) {
            "openlauncher-desktop.exe"
        } else {
            "openlauncher-desktop"
        };
        let desktop_exe = dir.join(desktop_name);
        if desktop_exe.exists() {
            std::process::Command::new(desktop_exe).spawn()?;
            return Ok(());
        }
    }

    let _ = rustls::crypto::ring::default_provider().install_default();
    let cli = Cli::parse();

    // Never emit logs to stdout when running stdio MCP mode.
    if !matches!(cli.command, Commands::Mcp { .. }) {
        tracing_subscriber::fmt()
            .with_env_filter(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "openlauncher=info".into()),
            )
            .init();
    }

    match cli.command {
        Commands::Inspect {
            dir,
            json,
            game_id,
            name,
        } => {
            let report = inspect_workspace(&dir, game_id.as_deref(), name.as_deref())?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!(
                    "Engine: {} | Files: {} | Size: {} bytes",
                    report.detected_engine, report.total_files, report.total_bytes
                );
                for (target, cfg) in &report.detected_targets {
                    println!("  Target `{target}` -> {}", cfg.entrypoint);
                }
                for w in &report.warnings {
                    println!("  Warning: {w}");
                }
            }
        }
        Commands::Init {
            dir,
            game_id,
            name,
            key,
        } => {
            let key_path = key.unwrap_or_else(default_key_path);
            let (cfg, cfg_path, pubkey) =
                init_workspace(&dir, game_id.as_deref(), name.as_deref(), &key_path)?;
            println!(
                "Initialized `{}` ({}) at {}\nPublisher public key: {}",
                cfg.game.id,
                cfg.game.version,
                cfg_path.display(),
                pubkey
            );
        }
        Commands::Pack { dir, key } => {
            let key_path = key.unwrap_or_else(default_key_path);
            let summary = pack_workspace(&dir, &key_path, None).await?;
            println!(
                "Packed {} v{} ({} bytes, {} unique chunks)\nManifest: {}",
                summary.manifest.unsigned.game_id,
                summary.manifest.unsigned.version,
                summary.manifest.unsigned.total_size,
                summary.manifest.unsigned.unique_chunk_count,
                summary.manifest_path.display()
            );
        }
        Commands::Publish {
            dir,
            index_url,
            key,
            upload_webseed,
            seed,
            local_minimal,
            data_dir,
        } => {
            let key_path = key.unwrap_or_else(default_key_path);
            let p2p_dir = data_dir.unwrap_or_else(default_data_dir).join("publisher-p2p");
            let mode = if local_minimal {
                P2pMode::LocalMinimal
            } else {
                P2pMode::PublicN0
            };
            let p2p = P2pNode::start(&p2p_dir, mode).await?;
            let summary =
                publish_workspace(&dir, &index_url, &key_path, upload_webseed, &p2p).await?;
            println!("{}", serde_json::to_string_pretty(&summary)?);

            if seed {
                println!("Seeding {} on iroh EndpointId {}. Press Ctrl+C to stop.", summary.game_id, summary.endpoint_id);
                keep_seeding_loop(&p2p, &index_url, &summary.release_id).await?;
            }
            p2p.shutdown().await?;
        }
        Commands::Seed {
            dir,
            index_url,
            key,
            local_minimal,
            data_dir,
        } => {
            let key_path = key.unwrap_or_else(default_key_path);
            let p2p_dir = data_dir.unwrap_or_else(default_data_dir).join("publisher-p2p");
            let mode = if local_minimal {
                P2pMode::LocalMinimal
            } else {
                P2pMode::PublicN0
            };
            let p2p = P2pNode::start(&p2p_dir, mode).await?;
            let packed = pack_workspace(&dir, &key_path, Some(&p2p)).await?;
            println!(
                "Seeding {} ({}) on EndpointId {}. Press Ctrl+C to stop.",
                packed.manifest.unsigned.game_id,
                packed.manifest.unsigned.release_id,
                p2p.endpoint_id()
            );
            p2p.announce_on_gossip(&packed.manifest.unsigned.release_id, vec![])
                .await;
            keep_seeding_loop(&p2p, &index_url, &packed.manifest.unsigned.release_id).await?;
            p2p.shutdown().await?;
        }
        Commands::Download {
            game_id,
            out,
            index_url,
            local_minimal,
            data_dir,
        } => {
            let p2p_dir = data_dir.unwrap_or_else(default_data_dir).join("cli-download-p2p");
            let mode = if local_minimal {
                P2pMode::LocalMinimal
            } else {
                P2pMode::PublicN0
            };
            let manifest = download_to_dir(&game_id, &index_url, &out, &p2p_dir, mode).await?;
            println!(
                "Downloaded and verified {} v{} to {}",
                manifest.unsigned.game_id,
                manifest.unsigned.version,
                out.display()
            );
        }
        Commands::Daemon {
            bind,
            index_url,
            data_dir,
            local_minimal,
        } => {
            let dir = data_dir.unwrap_or_else(default_data_dir);
            let mode = if local_minimal {
                P2pMode::LocalMinimal
            } else {
                P2pMode::PublicN0
            };
            let daemon = DaemonHandle::start(dir, index_url, mode).await?;
            let (addr, _handle) = serve_daemon_http(daemon, bind).await?;
            println!("OpenLauncher daemon running on http://{addr}");
            tokio::signal::ctrl_c().await?;
        }
        Commands::Mcp { local_minimal } => {
            let mode = if local_minimal {
                P2pMode::LocalMinimal
            } else {
                P2pMode::PublicN0
            };
            run_mcp_stdio(mode).await?;
        }
    }

    Ok(())
}

async fn keep_seeding_loop(p2p: &P2pNode, index_url: &str, release_id: &str) -> Result<()> {
    let base = index_url.trim_end_matches('/');
    let http = reqwest::Client::new();
    let mut interval = tokio::time::interval(Duration::from_secs(25));

    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                break;
            }
            _ = interval.tick() => {
                let _resp: Result<SwarmAnnounceResponse, _> = async {
                    http.post(format!("{base}/v1/swarm/announce"))
                        .json(&SwarmAnnounceRequest {
                            release_id: release_id.to_string(),
                            endpoint_id: p2p.endpoint_id().to_string(),
                            endpoint_addr_json: p2p.endpoint_addr_json()?,
                            seeding: true,
                        })
                        .send()
                        .await?
                        .error_for_status()?
                        .json()
                        .await
                        .map_err(anyhow::Error::from)
                }.await;
            }
        }
    }
    Ok(())
}
