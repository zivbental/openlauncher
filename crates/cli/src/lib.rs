pub mod mcp;

use anyhow::{Context, Result, bail};
use chrono::Utc;
use openlauncher_chunker::{PackOutput, pack_directory, reconstruct_directory};
use openlauncher_p2p::{P2pMode, P2pNode};
use openlauncher_protocol::{
    CreateGameRequest, OpenLauncherConfig, PublishReleaseRequest, PublisherKeypair,
    RegisterPublisherRequest, ReleaseManifest, SwarmAnnounceRequest, SwarmAnnounceResponse,
    UnsignedReleaseManifest,
};
use openlauncher_runtime::inspect_workspace;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const DEFAULT_INDEX_URL: &str = "http://127.0.0.1:8080";

pub struct PackSummary {
    pub config: OpenLauncherConfig,
    pub manifest: ReleaseManifest,
    pub pack: PackOutput,
    pub manifest_path: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublishSummary {
    pub game_id: String,
    pub release_id: String,
    pub version: String,
    pub total_size: u64,
    pub unique_chunks: usize,
    pub hash_seq_root: String,
    pub webseed_uploaded: bool,
    pub endpoint_id: String,
}

pub fn default_home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".openlauncher")
}

pub fn default_key_path() -> PathBuf {
    default_home_dir().join("publisher-key.json")
}

pub fn default_data_dir() -> PathBuf {
    default_home_dir().join("data")
}

pub fn init_workspace(
    dir: &Path,
    game_id: Option<&str>,
    name: Option<&str>,
    key_path: &Path,
) -> Result<(OpenLauncherConfig, PathBuf, String)> {
    let inspection = inspect_workspace(dir, game_id, name)?;
    let cfg_path = dir.join("openlauncher.toml");
    inspection.suggested_config.save(&cfg_path)?;
    let kp = PublisherKeypair::load_or_create(key_path)?;
    Ok((inspection.suggested_config, cfg_path, kp.pubkey_hex()))
}

pub async fn pack_workspace(
    dir: &Path,
    key_path: &Path,
    p2p: Option<&P2pNode>,
) -> Result<PackSummary> {
    let cfg_path = dir.join("openlauncher.toml");
    let config = OpenLauncherConfig::load(&cfg_path)?;
    let build_root = dir.join(&config.build.root);
    let pack = pack_directory(&build_root, &config.build.ignore)?;
    let kp = PublisherKeypair::load_or_create(key_path)?;

    let release_id = format!("rel-{}", uuid::Uuid::new_v4().simple());
    let hash_seq_root = match p2p {
        Some(node) => {
            node.import_release_chunks(&release_id, &pack.unique_chunks, &pack.chunk_data)
                .await?
        }
        None => {
            let mut hasher = blake3::Hasher::new();
            for h in &pack.unique_chunks {
                hasher.update(h.as_bytes());
            }
            hasher.finalize().to_hex().to_string()
        }
    };

    let unsigned = UnsignedReleaseManifest {
        schema_version: 1,
        release_id,
        game_id: config.game.id.clone(),
        version: config.game.version.clone(),
        channel: config.game.channel.clone(),
        created_at: Utc::now(),
        total_size: pack.total_size,
        unique_chunk_count: pack.unique_chunks.len(),
        runtime_profile: config.runtime.profile.clone(),
        targets: config.targets.clone(),
        files: pack.files.clone(),
        hash_seq_root,
        publisher_pubkey_hex: String::new(),
    };

    let manifest = kp.sign_manifest(unsigned)?;
    manifest.validate()?;

    let meta_dir = dir.join(".openlauncher");
    std::fs::create_dir_all(&meta_dir)?;
    let manifest_path = meta_dir.join("manifest.json");
    std::fs::write(&manifest_path, serde_json::to_string_pretty(&manifest)?)?;

    Ok(PackSummary {
        config,
        manifest,
        pack,
        manifest_path,
    })
}

pub async fn publish_workspace(
    dir: &Path,
    index_url: &str,
    key_path: &Path,
    upload_webseed: bool,
    p2p: &P2pNode,
) -> Result<PublishSummary> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let base = index_url.trim_end_matches('/');
    let packed = pack_workspace(dir, key_path, Some(p2p)).await?;
    let (publisher_slug, _) = packed.config.publisher_and_slug()?;

    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()?;

    http.post(format!("{base}/v1/publishers"))
        .json(&RegisterPublisherRequest {
            slug: publisher_slug.to_string(),
            display_name: publisher_slug.to_string(),
            pubkey_hex: packed.manifest.unsigned.publisher_pubkey_hex.clone(),
        })
        .send()
        .await
        .context("failed to register publisher on index-api")?
        .error_for_status()?;

    http.post(format!("{base}/v1/games"))
        .json(&CreateGameRequest {
            id: packed.config.game.id.clone(),
            name: packed.config.game.name.clone(),
            description: packed.config.game.description.clone(),
        })
        .send()
        .await?
        .error_for_status()?;

    if upload_webseed {
        for hash in &packed.pack.unique_chunks {
            let bytes = packed
                .pack
                .chunk_data
                .get(hash)
                .context("missing chunk during webseed upload")?
                .clone();
            http.put(format!("{base}/v1/webseed/chunks/{hash}"))
                .body(bytes)
                .send()
                .await?
                .error_for_status()
                .with_context(|| format!("failed to upload webseed chunk {hash}"))?;
        }
    }

    http.post(format!("{base}/v1/releases"))
        .json(&PublishReleaseRequest {
            manifest: packed.manifest.clone(),
        })
        .send()
        .await?
        .error_for_status()?;

    let _announce: SwarmAnnounceResponse = http
        .post(format!("{base}/v1/swarm/announce"))
        .json(&SwarmAnnounceRequest {
            release_id: packed.manifest.unsigned.release_id.clone(),
            endpoint_id: p2p.endpoint_id().to_string(),
            endpoint_addr_json: p2p.endpoint_addr_json()?,
            seeding: true,
        })
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    p2p.announce_on_gossip(&packed.manifest.unsigned.release_id, vec![])
        .await;

    Ok(PublishSummary {
        game_id: packed.manifest.unsigned.game_id.clone(),
        release_id: packed.manifest.unsigned.release_id.clone(),
        version: packed.manifest.unsigned.version.clone(),
        total_size: packed.manifest.unsigned.total_size,
        unique_chunks: packed.manifest.unsigned.unique_chunk_count,
        hash_seq_root: packed.manifest.unsigned.hash_seq_root.clone(),
        webseed_uploaded: upload_webseed,
        endpoint_id: p2p.endpoint_id().to_string(),
    })
}

pub async fn download_to_dir(
    game_id: &str,
    index_url: &str,
    out_dir: &Path,
    p2p_dir: &Path,
    mode: P2pMode,
) -> Result<ReleaseManifest> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let base = index_url.trim_end_matches('/');
    let (publisher, slug) = openlauncher_protocol::parse_game_id(game_id)?;
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()?;

    let detail: openlauncher_protocol::GameDetail = http
        .get(format!("{base}/v1/games/{publisher}/{slug}"))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let manifest = detail
        .latest_manifest
        .context("game has no published releases")?;
    manifest.validate()?;

    let p2p = P2pNode::start(p2p_dir, mode).await?;
    let announce: SwarmAnnounceResponse = http
        .post(format!("{base}/v1/swarm/announce"))
        .json(&SwarmAnnounceRequest {
            release_id: manifest.unsigned.release_id.clone(),
            endpoint_id: p2p.endpoint_id().to_string(),
            endpoint_addr_json: p2p.endpoint_addr_json()?,
            seeding: false,
        })
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let peer_addrs: Vec<String> = announce
        .peers
        .into_iter()
        .map(|p| p.endpoint_addr_json)
        .collect();
    let webseeds = if announce.webseed_urls.is_empty() {
        detail.webseed_urls
    } else {
        announce.webseed_urls
    };

    p2p.ensure_release_chunks(&manifest, &peer_addrs, &webseeds, |_| {})
        .await?;

    let mut chunks = std::collections::HashMap::new();
    for hash in manifest.unique_chunk_hashes() {
        chunks.insert(hash.clone(), p2p.get_chunk_bytes(&hash).await?);
    }

    let manifest_clone = manifest.clone();
    let out_clone = out_dir.to_path_buf();
    tokio::task::spawn_blocking(move || {
        reconstruct_directory(&manifest_clone, &out_clone, |h| {
            chunks
                .get(h)
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("missing chunk {h}"))
        })
    })
    .await??;

    p2p.shutdown().await?;
    if !out_dir.exists() {
        bail!("download finished but output directory missing");
    }
    Ok(manifest)
}
