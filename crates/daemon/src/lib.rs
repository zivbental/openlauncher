use anyhow::{Context, Result, bail};
use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use bytes::Bytes;
use chrono::{DateTime, Utc};
use openlauncher_chunker::{compute_delta_plan, reconstruct_directory};
use openlauncher_p2p::{P2pMode, P2pNode, TransferSummary};
use openlauncher_protocol::{
    DaemonStatus, DownloadProgressSnapshot, GameDetail, GameSummary, InstallRequest,
    InstalledGameRecord, ReleaseManifest, SwarmAnnounceRequest, SwarmAnnounceResponse,
};
use openlauncher_runtime::launch_installed_game;
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::task::JoinHandle;
use tower_http::cors::CorsLayer;
use tracing::{info, warn};

#[derive(Clone)]
pub struct DaemonHandle {
    inner: Arc<DaemonInner>,
}

struct DaemonInner {
    data_dir: PathBuf,
    default_index_url: Arc<Mutex<String>>,
    db: Arc<Mutex<Connection>>,
    p2p: P2pNode,
    http: reqwest::Client,
    downloads: Arc<Mutex<HashMap<String, DownloadProgressSnapshot>>>,
}

#[derive(Debug, Clone)]
pub struct InstallResult {
    pub record: InstalledGameRecord,
    pub transfer: TransferSummary,
}

impl DaemonHandle {
    pub async fn start(
        data_dir: PathBuf,
        default_index_url: String,
        p2p_mode: P2pMode,
    ) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        std::fs::create_dir_all(data_dir.join("apps"))?;

        let db_path = data_dir.join("daemon.db");
        let conn = Connection::open(&db_path)
            .with_context(|| format!("failed to open daemon db at {}", db_path.display()))?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS installed_games (
                game_id TEXT PRIMARY KEY,
                release_id TEXT NOT NULL,
                name TEXT NOT NULL,
                version TEXT NOT NULL,
                install_dir TEXT NOT NULL,
                total_size INTEGER NOT NULL,
                seeding INTEGER NOT NULL DEFAULT 1,
                installed_at TEXT NOT NULL,
                manifest_json TEXT NOT NULL
            );
            ",
        )?;

        let p2p = P2pNode::start(&data_dir.join("p2p"), p2p_mode).await?;
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()?;

        let handle = Self {
            inner: Arc::new(DaemonInner {
                data_dir,
                default_index_url: Arc::new(Mutex::new(
                    default_index_url.trim_end_matches('/').to_string(),
                )),
                db: Arc::new(Mutex::new(conn)),
                p2p,
                http,
                downloads: Arc::new(Mutex::new(HashMap::new())),
            }),
        };

        handle.spawn_announce_loop();
        Ok(handle)
    }

    pub fn p2p(&self) -> &P2pNode {
        &self.inner.p2p
    }

    pub fn default_index_url(&self) -> String {
        self.inner.default_index_url.lock().unwrap().clone()
    }

    pub fn set_default_index_url(&self, url: String) {
        *self.inner.default_index_url.lock().unwrap() = url.trim_end_matches('/').to_string();
    }

    pub fn status(&self) -> Result<DaemonStatus> {
        let installed = self.list_installed()?;
        let seeding_count = installed.iter().filter(|g| g.seeding).count();
        Ok(DaemonStatus {
            endpoint_id: self.inner.p2p.endpoint_id().to_string(),
            endpoint_addr_json: self.inner.p2p.endpoint_addr_json()?,
            data_dir: self.inner.data_dir.display().to_string(),
            index_url: self.default_index_url(),
            installed_count: installed.len(),
            seeding_count,
        })
    }

    pub async fn fetch_catalog(&self, index_url: Option<&str>) -> Result<Vec<GameSummary>> {
        let base = index_url
            .map(|s| s.trim_end_matches('/').to_string())
            .unwrap_or_else(|| self.default_index_url());
        let resp = self
            .inner
            .http
            .get(format!("{base}/v1/games"))
            .send()
            .await
            .context("failed to reach index-api /v1/games")?;
        if !resp.status().is_success() {
            bail!("index-api returned HTTP {}", resp.status());
        }
        Ok(resp.json().await?)
    }

    pub fn list_installed(&self) -> Result<Vec<InstalledGameRecord>> {
        let db = self.inner.db.lock().unwrap();
        let mut stmt = db.prepare(
            "SELECT game_id, release_id, name, version, install_dir, total_size, seeding, installed_at, manifest_json
             FROM installed_games ORDER BY installed_at DESC",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            let manifest_raw: String = row.get(8)?;
            let manifest: ReleaseManifest = serde_json::from_str(&manifest_raw)?;
            let installed_raw: String = row.get(7)?;
            let installed_at = DateTime::parse_from_rfc3339(&installed_raw)
                .map(|d| d.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now());
            out.push(InstalledGameRecord {
                game_id: row.get(0)?,
                release_id: row.get(1)?,
                name: row.get(2)?,
                version: row.get(3)?,
                install_dir: row.get(4)?,
                total_size: row.get::<_, i64>(5)? as u64,
                seeding: row.get::<_, i64>(6)? != 0,
                installed_at,
                manifest,
            });
        }
        Ok(out)
    }

    pub fn get_installed(&self, game_id: &str) -> Result<Option<InstalledGameRecord>> {
        let db = self.inner.db.lock().unwrap();
        let row = db
            .query_row(
                "SELECT game_id, release_id, name, version, install_dir, total_size, seeding, installed_at, manifest_json
                 FROM installed_games WHERE game_id = ?1",
                params![game_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, i64>(5)?,
                        row.get::<_, i64>(6)?,
                        row.get::<_, String>(7)?,
                        row.get::<_, String>(8)?,
                    ))
                },
            )
            .optional()?;
        match row {
            Some((game_id, release_id, name, version, install_dir, total_size, seeding, installed_raw, manifest_raw)) => {
                let manifest: ReleaseManifest = serde_json::from_str(&manifest_raw)?;
                let installed_at = DateTime::parse_from_rfc3339(&installed_raw)
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now());
                Ok(Some(InstalledGameRecord {
                    game_id,
                    release_id,
                    name,
                    version,
                    install_dir,
                    total_size: total_size as u64,
                    seeding: seeding != 0,
                    installed_at,
                    manifest,
                }))
            }
            None => Ok(None),
        }
    }

    pub fn list_downloads(&self) -> Vec<DownloadProgressSnapshot> {
        self.inner
            .downloads
            .lock()
            .unwrap()
            .values()
            .cloned()
            .collect()
    }

    pub async fn install_or_update_game(
        &self,
        index_url: Option<&str>,
        game_id: &str,
        override_install_dir: Option<&Path>,
    ) -> Result<InstallResult> {
        let base = index_url
            .map(|s| s.trim_end_matches('/').to_string())
            .unwrap_or_else(|| self.default_index_url());
        let (publisher, slug) = openlauncher_protocol::parse_game_id(game_id)?;

        let detail_resp = self
            .inner
            .http
            .get(format!("{base}/v1/games/{publisher}/{slug}"))
            .send()
            .await
            .context("failed to query game detail from index-api")?;
        if !detail_resp.status().is_success() {
            bail!("index-api /v1/games/{publisher}/{slug} returned HTTP {}", detail_resp.status());
        }
        let detail: GameDetail = detail_resp.json().await?;
        let manifest = detail
            .latest_manifest
            .context("game has no published releases yet")?;
        manifest.validate()?;

        // Request active swarm peers + webseed URLs.
        let announce_resp: SwarmAnnounceResponse = self
            .inner
            .http
            .post(format!("{base}/v1/swarm/announce"))
            .json(&SwarmAnnounceRequest {
                release_id: manifest.unsigned.release_id.clone(),
                endpoint_id: self.inner.p2p.endpoint_id().to_string(),
                endpoint_addr_json: self.inner.p2p.endpoint_addr_json()?,
                seeding: false,
            })
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let peer_addrs: Vec<String> = announce_resp
            .peers
            .into_iter()
            .map(|p| p.endpoint_addr_json)
            .collect();
        let webseed_urls = if announce_resp.webseed_urls.is_empty() {
            detail.webseed_urls
        } else {
            announce_resp.webseed_urls
        };

        let unique_hashes = manifest.unique_chunk_hashes();
        let total_chunks = unique_hashes.len();
        let release_id = manifest.unsigned.release_id.clone();
        let version = manifest.unsigned.version.clone();

        {
            let mut dl = self.inner.downloads.lock().unwrap();
            dl.insert(
                game_id.to_string(),
                DownloadProgressSnapshot {
                    game_id: game_id.to_string(),
                    release_id: release_id.clone(),
                    version: version.clone(),
                    stage: "downloading".to_string(),
                    total_chunks,
                    completed_chunks: 0,
                    reused_chunks: 0,
                    p2p_chunks: 0,
                    webseed_chunks: 0,
                    bytes_downloaded: 0,
                    bytes_total: manifest.unsigned.total_size,
                    active_peers: peer_addrs.len(),
                    error: None,
                },
            );
        }

        let downloads_ref = self.inner.downloads.clone();
        let gid = game_id.to_string();
        let rid = release_id.clone();
        let ver = version.clone();

        let transfer_res = self
            .inner
            .p2p
            .ensure_release_chunks(&manifest, &peer_addrs, &webseed_urls, move |p| {
                let mut dl = downloads_ref.lock().unwrap();
                dl.insert(
                    gid.clone(),
                    DownloadProgressSnapshot {
                        game_id: gid.clone(),
                        release_id: rid.clone(),
                        version: ver.clone(),
                        stage: "downloading".to_string(),
                        total_chunks: p.total_chunks,
                        completed_chunks: p.completed_chunks,
                        reused_chunks: p.reused_chunks,
                        p2p_chunks: p.p2p_chunks,
                        webseed_chunks: p.webseed_chunks,
                        bytes_downloaded: p.bytes_downloaded,
                        bytes_total: p.bytes_total,
                        active_peers: p.active_peers,
                        error: None,
                    },
                );
            })
            .await;

        let transfer = match transfer_res {
            Ok(t) => t,
            Err(err) => {
                if let Some(snap) = self.inner.downloads.lock().unwrap().get_mut(game_id) {
                    snap.stage = "failed".to_string();
                    snap.error = Some(format!("{err:#}"));
                }
                return Err(err);
            }
        };

        if let Some(snap) = self.inner.downloads.lock().unwrap().get_mut(game_id) {
            snap.stage = "verifying".to_string();
        }

        // Load all chunks from local FsStore and reconstruct game directory.
        let mut chunk_cache: HashMap<String, Bytes> = HashMap::with_capacity(unique_hashes.len());
        for hash in &unique_hashes {
            let bytes = self.inner.p2p.get_chunk_bytes(hash).await?;
            chunk_cache.insert(hash.clone(), bytes);
        }

        // Compute delta summary purely for logging/diagnostics.
        let _plan = compute_delta_plan(&manifest, |h| chunk_cache.contains_key(h));

        let install_dir = override_install_dir
            .map(PathBuf::from)
            .unwrap_or_else(|| self.inner.data_dir.join("apps").join(format!("{publisher}__{slug}")));

        let manifest_for_recon = manifest.clone();
        let install_dir_clone = install_dir.clone();
        tokio::task::spawn_blocking(move || {
            reconstruct_directory(&manifest_for_recon, &install_dir_clone, |h| {
                chunk_cache
                    .get(h)
                    .cloned()
                    .with_context(|| format!("chunk `{h}` missing after download"))
            })
        })
        .await??;

        let now = Utc::now();
        let manifest_json = serde_json::to_string(&manifest)?;
        {
            let db = self.inner.db.lock().unwrap();
            db.execute(
                "INSERT INTO installed_games (game_id, release_id, name, version, install_dir, total_size, seeding, installed_at, manifest_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?8)
                 ON CONFLICT(game_id) DO UPDATE SET
                    release_id = excluded.release_id,
                    name = excluded.name,
                    version = excluded.version,
                    install_dir = excluded.install_dir,
                    total_size = excluded.total_size,
                    installed_at = excluded.installed_at,
                    manifest_json = excluded.manifest_json",
                params![
                    game_id,
                    manifest.unsigned.release_id,
                    detail.game.name,
                    manifest.unsigned.version,
                    install_dir.display().to_string(),
                    manifest.unsigned.total_size as i64,
                    now.to_rfc3339(),
                    manifest_json,
                ],
            )?;
        }

        // Announce as active seeder now that all chunks are verified locally.
        let _ = self
            .inner
            .http
            .post(format!("{base}/v1/swarm/announce"))
            .json(&SwarmAnnounceRequest {
                release_id: manifest.unsigned.release_id.clone(),
                endpoint_id: self.inner.p2p.endpoint_id().to_string(),
                endpoint_addr_json: self.inner.p2p.endpoint_addr_json()?,
                seeding: true,
            })
            .send()
            .await;

        if let Some(snap) = self.inner.downloads.lock().unwrap().get_mut(game_id) {
            snap.stage = "completed".to_string();
        }

        let record = InstalledGameRecord {
            game_id: game_id.to_string(),
            release_id: manifest.unsigned.release_id.clone(),
            name: detail.game.name,
            version: manifest.unsigned.version.clone(),
            install_dir: install_dir.display().to_string(),
            total_size: manifest.unsigned.total_size,
            seeding: true,
            installed_at: now,
            manifest,
        };

        Ok(InstallResult { record, transfer })
    }

    pub async fn launch_game(&self, game_id: &str) -> Result<openlauncher_runtime::LaunchedProcess> {
        let installed = self
            .get_installed(game_id)?
            .with_context(|| format!("game `{game_id}` is not installed"))?;
        let install_dir = PathBuf::from(&installed.install_dir);
        launch_installed_game(&installed.manifest, &install_dir, &self.inner.data_dir).await
    }

    pub async fn set_seeding(&self, game_id: &str, seeding: bool) -> Result<()> {
        {
            let db = self.inner.db.lock().unwrap();
            db.execute(
                "UPDATE installed_games SET seeding = ?1 WHERE game_id = ?2",
                params![if seeding { 1 } else { 0 }, game_id],
            )?;
        }
        if let Some(rec) = self.get_installed(game_id)? {
            let base = self.default_index_url();
            let _ = self
                .inner
                .http
                .post(format!("{base}/v1/swarm/announce"))
                .json(&SwarmAnnounceRequest {
                    release_id: rec.release_id,
                    endpoint_id: self.inner.p2p.endpoint_id().to_string(),
                    endpoint_addr_json: self.inner.p2p.endpoint_addr_json()?,
                    seeding,
                })
                .send()
                .await;
        }
        Ok(())
    }

    pub fn uninstall_game(&self, game_id: &str) -> Result<()> {
        if let Some(rec) = self.get_installed(game_id)? {
            let path = PathBuf::from(&rec.install_dir);
            if path.exists() {
                std::fs::remove_dir_all(&path)?;
            }
            let db = self.inner.db.lock().unwrap();
            db.execute("DELETE FROM installed_games WHERE game_id = ?1", params![game_id])?;
        }
        Ok(())
    }

    fn spawn_announce_loop(&self) {
        let this = self.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(30));
            loop {
                interval.tick().await;
                let Ok(installed) = this.list_installed() else {
                    continue;
                };
                let base = this.default_index_url();
                let Ok(addr_json) = this.inner.p2p.endpoint_addr_json() else {
                    continue;
                };
                let eid = this.inner.p2p.endpoint_id().to_string();
                for rec in installed.into_iter().filter(|r| r.seeding) {
                    let res = this
                        .inner
                        .http
                        .post(format!("{base}/v1/swarm/announce"))
                        .json(&SwarmAnnounceRequest {
                            release_id: rec.release_id,
                            endpoint_id: eid.clone(),
                            endpoint_addr_json: addr_json.clone(),
                            seeding: true,
                        })
                        .send()
                        .await;
                    if let Err(err) = res {
                        warn!("periodic swarm announce failed: {err}");
                    }
                }
            }
        });
    }
}

pub async fn serve_daemon_http(
    daemon: DaemonHandle,
    bind: SocketAddr,
) -> Result<(SocketAddr, JoinHandle<Result<()>>)> {
    let app = Router::new()
        .route("/v1/daemon/status", get(http_status))
        .route("/v1/daemon/catalog", get(http_catalog))
        .route("/v1/daemon/installed", get(http_installed))
        .route("/v1/daemon/downloads", get(http_downloads))
        .route("/v1/daemon/install", post(http_install))
        .route("/v1/daemon/launch/{publisher}/{slug}", post(http_launch))
        .route("/v1/daemon/seeding/{publisher}/{slug}", post(http_toggle_seeding))
        .route("/v1/daemon/installed/{publisher}/{slug}", delete(http_uninstall))
        .layer(CorsLayer::permissive())
        .with_state(daemon);

    let listener = tokio::net::TcpListener::bind(bind).await?;
    let addr = listener.local_addr()?;
    info!("OpenLauncher Daemon HTTP API listening on http://{addr}");
    let handle = tokio::spawn(async move {
        axum::serve(listener, app).await?;
        Ok(())
    });
    Ok((addr, handle))
}

struct DaemonHttpError(StatusCode, String);

impl IntoResponse for DaemonHttpError {
    fn into_response(self) -> Response {
        (self.0, Json(serde_json::json!({ "error": self.1 }))).into_response()
    }
}

impl From<anyhow::Error> for DaemonHttpError {
    fn from(err: anyhow::Error) -> Self {
        Self(StatusCode::BAD_REQUEST, format!("{err:#}"))
    }
}

async fn http_status(State(d): State<DaemonHandle>) -> Result<Json<DaemonStatus>, DaemonHttpError> {
    Ok(Json(d.status()?))
}

async fn http_catalog(State(d): State<DaemonHandle>) -> Result<Json<Vec<GameSummary>>, DaemonHttpError> {
    Ok(Json(d.fetch_catalog(None).await?))
}

async fn http_installed(State(d): State<DaemonHandle>) -> Result<Json<Vec<InstalledGameRecord>>, DaemonHttpError> {
    Ok(Json(d.list_installed()?))
}

async fn http_downloads(State(d): State<DaemonHandle>) -> Json<Vec<DownloadProgressSnapshot>> {
    Json(d.list_downloads())
}

async fn http_install(
    State(d): State<DaemonHandle>,
    Json(req): Json<InstallRequest>,
) -> Result<Json<InstalledGameRecord>, DaemonHttpError> {
    let res = d
        .install_or_update_game(req.index_url.as_deref(), &req.game_id, None)
        .await?;
    Ok(Json(res.record))
}

async fn http_launch(
    State(d): State<DaemonHandle>,
    AxumPath((publisher, slug)): AxumPath<(String, String)>,
) -> Result<Json<serde_json::Value>, DaemonHttpError> {
    let game_id = format!("{publisher}/{slug}");
    let proc = d.launch_game(&game_id).await?;
    Ok(Json(serde_json::json!({
        "launched": true,
        "game_id": game_id,
        "target": proc.target_triple,
        "entrypoint": proc.entrypoint_path,
        "save_dir": proc.save_dir,
    })))
}

#[derive(serde::Deserialize)]
struct SeedingBody {
    seeding: bool,
}

async fn http_toggle_seeding(
    State(d): State<DaemonHandle>,
    AxumPath((publisher, slug)): AxumPath<(String, String)>,
    Json(body): Json<SeedingBody>,
) -> Result<StatusCode, DaemonHttpError> {
    let game_id = format!("{publisher}/{slug}");
    d.set_seeding(&game_id, body.seeding).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn http_uninstall(
    State(d): State<DaemonHandle>,
    AxumPath((publisher, slug)): AxumPath<(String, String)>,
) -> Result<StatusCode, DaemonHttpError> {
    let game_id = format!("{publisher}/{slug}");
    d.uninstall_game(&game_id)?;
    Ok(StatusCode::NO_CONTENT)
}
