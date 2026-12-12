use crate::manifest::ReleaseManifest;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterPublisherRequest {
    pub slug: String,
    pub display_name: String,
    pub pubkey_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublisherRecord {
    pub slug: String,
    pub display_name: String,
    pub pubkey_hex: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateGameRequest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishReleaseRequest {
    pub manifest: ReleaseManifest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameSummary {
    pub id: String,
    pub publisher_slug: String,
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    pub latest_version: Option<String>,
    pub latest_release_id: Option<String>,
    pub total_size: u64,
    pub active_seeders: usize,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameDetail {
    pub game: GameSummary,
    pub latest_manifest: Option<ReleaseManifest>,
    pub webseed_urls: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerHint {
    pub endpoint_id: String,
    pub endpoint_addr_json: String,
    pub last_seen_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwarmAnnounceRequest {
    pub release_id: String,
    pub endpoint_id: String,
    pub endpoint_addr_json: String,
    pub seeding: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwarmAnnounceResponse {
    pub release_id: String,
    pub peers: Vec<PeerHint>,
    pub webseed_urls: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonStatus {
    pub endpoint_id: String,
    pub endpoint_addr_json: String,
    pub data_dir: String,
    pub index_url: String,
    pub installed_count: usize,
    pub seeding_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgressSnapshot {
    pub game_id: String,
    pub release_id: String,
    pub version: String,
    pub stage: String,
    pub total_chunks: usize,
    pub completed_chunks: usize,
    pub reused_chunks: usize,
    pub p2p_chunks: usize,
    pub webseed_chunks: usize,
    pub bytes_downloaded: u64,
    pub bytes_total: u64,
    pub active_peers: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledGameRecord {
    pub game_id: String,
    pub release_id: String,
    pub name: String,
    pub version: String,
    pub install_dir: String,
    pub total_size: u64,
    pub seeding: bool,
    pub installed_at: DateTime<Utc>,
    pub manifest: ReleaseManifest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallRequest {
    pub game_id: String,
    #[serde(default)]
    pub index_url: Option<String>,
}
