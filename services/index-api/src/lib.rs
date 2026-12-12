use anyhow::{Context, Result};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use openlauncher_protocol::{
    CreateGameRequest, GameDetail, GameSummary, PeerHint, PublishReleaseRequest, PublisherRecord,
    RegisterPublisherRequest, ReleaseManifest, SwarmAnnounceRequest, SwarmAnnounceResponse,
    parse_game_id,
};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tower_http::cors::CorsLayer;

const PEER_TTL_SECS: u64 = 90;

#[derive(Clone)]
pub struct IndexState {
    db: Arc<Mutex<Connection>>,
    swarms: Arc<Mutex<HashMap<String, HashMap<String, PeerHint>>>>,
    webseed_dir: PathBuf,
    public_base_url: Arc<Mutex<String>>,
}

impl IndexState {
    pub fn open(db_path: PathBuf, webseed_dir: PathBuf, public_base_url: String) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::create_dir_all(&webseed_dir)?;

        let conn = Connection::open(&db_path)
            .with_context(|| format!("failed to open index db at {}", db_path.display()))?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS publishers (
                slug TEXT PRIMARY KEY,
                display_name TEXT NOT NULL,
                pubkey_hex TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS games (
                id TEXT PRIMARY KEY,
                publisher_slug TEXT NOT NULL,
                slug TEXT NOT NULL,
                name TEXT NOT NULL,
                description TEXT,
                latest_release_id TEXT,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS releases (
                release_id TEXT PRIMARY KEY,
                game_id TEXT NOT NULL,
                version TEXT NOT NULL,
                channel TEXT NOT NULL,
                total_size INTEGER NOT NULL,
                manifest_json TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            ",
        )?;

        Ok(Self {
            db: Arc::new(Mutex::new(conn)),
            swarms: Arc::new(Mutex::new(HashMap::new())),
            webseed_dir,
            public_base_url: Arc::new(Mutex::new(public_base_url.trim_end_matches('/').to_string())),
        })
    }

    pub fn set_public_base_url(&self, base: String) {
        *self.public_base_url.lock().unwrap() = base.trim_end_matches('/').to_string();
    }

    fn webseed_urls(&self) -> Vec<String> {
        let base = self.public_base_url.lock().unwrap();
        if base.is_empty() {
            vec![]
        } else {
            vec![format!("{base}/v1/webseed")]
        }
    }
}

pub fn build_router(state: IndexState) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/v1/publishers", post(register_publisher))
        .route("/v1/games", get(list_games).post(create_game))
        .route("/v1/games/{publisher}/{slug}", get(get_game))
        .route("/v1/releases", post(publish_release))
        .route("/v1/releases/{release_id}", get(get_release))
        .route("/v1/swarm/announce", post(swarm_announce))
        .route(
            "/v1/webseed/chunks/{hash}",
            put(put_webseed_chunk).get(get_webseed_chunk),
        )
        .layer(DefaultBodyLimit::max(64 * 1024 * 1024))
        .layer(CorsLayer::permissive())
        .with_state(state)
}

pub async fn serve(state: IndexState, bind: std::net::SocketAddr) -> Result<(std::net::SocketAddr, tokio::task::JoinHandle<Result<()>>)> {
    let listener = tokio::net::TcpListener::bind(bind).await?;
    let local_addr = listener.local_addr()?;
    if state.public_base_url.lock().unwrap().is_empty() {
        state.set_public_base_url(format!("http://{local_addr}"));
    }
    let app = build_router(state);
    let handle = tokio::spawn(async move {
        axum::serve(listener, app).await?;
        Ok(())
    });
    Ok((local_addr, handle))
}

struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.0,
            Json(serde_json::json!({ "error": self.1 })),
        )
            .into_response()
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(err: anyhow::Error) -> Self {
        ApiError(StatusCode::BAD_REQUEST, format!("{err:#}"))
    }
}

async fn healthz() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

async fn register_publisher(
    State(state): State<IndexState>,
    Json(req): Json<RegisterPublisherRequest>,
) -> Result<Json<PublisherRecord>, ApiError> {
    if req.slug.trim().is_empty() {
        return Err(ApiError(StatusCode::BAD_REQUEST, "slug cannot be empty".into()));
    }
    let pub_bytes = hex_decode_32(&req.pubkey_hex)
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e.to_string()))?;
    let _ = pub_bytes;
    let now = Utc::now();
    let now_str = now.to_rfc3339();
    let db = state.db.lock().unwrap();
    db.execute(
        "INSERT INTO publishers (slug, display_name, pubkey_hex, created_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(slug) DO UPDATE SET display_name = excluded.display_name, pubkey_hex = excluded.pubkey_hex",
        params![req.slug, req.display_name, req.pubkey_hex, now_str],
    )
    .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(PublisherRecord {
        slug: req.slug,
        display_name: req.display_name,
        pubkey_hex: req.pubkey_hex,
        created_at: now,
    }))
}

async fn create_game(
    State(state): State<IndexState>,
    Json(req): Json<CreateGameRequest>,
) -> Result<Json<GameSummary>, ApiError> {
    let (publisher_slug, slug) = parse_game_id(&req.id)?;
    let now = Utc::now();
    let now_str = now.to_rfc3339();
    let db = state.db.lock().unwrap();
    let exists: Option<String> = db
        .query_row(
            "SELECT slug FROM publishers WHERE slug = ?1",
            params![publisher_slug],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    if exists.is_none() {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            format!("publisher `{publisher_slug}` must be registered first"),
        ));
    }

    db.execute(
        "INSERT INTO games (id, publisher_slug, slug, name, description, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, description = excluded.description, updated_at = excluded.updated_at",
        params![req.id, publisher_slug, slug, req.name, req.description, now_str],
    )
    .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(GameSummary {
        id: req.id.clone(),
        publisher_slug: publisher_slug.to_string(),
        slug: slug.to_string(),
        name: req.name,
        description: req.description,
        latest_version: None,
        latest_release_id: None,
        total_size: 0,
        active_seeders: 0,
        updated_at: now,
    }))
}

async fn publish_release(
    State(state): State<IndexState>,
    Json(req): Json<PublishReleaseRequest>,
) -> Result<Json<ReleaseManifest>, ApiError> {
    let manifest = req.manifest;
    manifest.validate()?;
    let (publisher_slug, slug) = parse_game_id(&manifest.unsigned.game_id)?;

    let db = state.db.lock().unwrap();
    let expected_pubkey: Option<String> = db
        .query_row(
            "SELECT pubkey_hex FROM publishers WHERE slug = ?1",
            params![publisher_slug],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let expected_pubkey = expected_pubkey.ok_or_else(|| {
        ApiError(
            StatusCode::FORBIDDEN,
            format!("publisher `{publisher_slug}` is not registered"),
        )
    })?;

    if expected_pubkey != manifest.unsigned.publisher_pubkey_hex {
        return Err(ApiError(
            StatusCode::FORBIDDEN,
            "manifest publisher_pubkey_hex does not match registered publisher key".into(),
        ));
    }

    let now_str = Utc::now().to_rfc3339();
    // Auto-upsert game entry if missing so AI publish flows can publish in one step.
    db.execute(
        "INSERT INTO games (id, publisher_slug, slug, name, description, latest_release_id, updated_at)
         VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6)
         ON CONFLICT(id) DO UPDATE SET latest_release_id = excluded.latest_release_id, updated_at = excluded.updated_at",
        params![
            manifest.unsigned.game_id,
            publisher_slug,
            slug,
            slug,
            manifest.unsigned.release_id,
            now_str
        ],
    )
    .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let manifest_json = serde_json::to_string(&manifest)
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    db.execute(
        "INSERT INTO releases (release_id, game_id, version, channel, total_size, manifest_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            manifest.unsigned.release_id,
            manifest.unsigned.game_id,
            manifest.unsigned.version,
            manifest.unsigned.channel,
            manifest.unsigned.total_size as i64,
            manifest_json,
            manifest.unsigned.created_at.to_rfc3339(),
        ],
    )
    .map_err(|e| ApiError(StatusCode::CONFLICT, format!("failed to store release: {e}")))?;

    Ok(Json(manifest))
}

async fn list_games(State(state): State<IndexState>) -> Result<Json<Vec<GameSummary>>, ApiError> {
    let db = state.db.lock().unwrap();
    let mut stmt = db
        .prepare(
            "SELECT g.id, g.publisher_slug, g.slug, g.name, g.description, g.latest_release_id, g.updated_at,
                    r.version, r.total_size
             FROM games g
             LEFT JOIN releases r ON r.release_id = g.latest_release_id
             ORDER BY g.updated_at DESC",
        )
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let mut rows = stmt
        .query([])
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let mut swarms = state.swarms.lock().unwrap();
    let now_unix = now_unix();

    let mut out = Vec::new();
    while let Some(row) = rows
        .next()
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    {
        let latest_release_id: Option<String> = row.get(5).unwrap();
        let active_seeders = latest_release_id
            .as_deref()
            .map(|rid| count_active_peers(&mut swarms, rid, now_unix))
            .unwrap_or(0);
        let updated_raw: String = row.get(6).unwrap();
        let updated_at = DateTime::parse_from_rfc3339(&updated_raw)
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());

        out.push(GameSummary {
            id: row.get(0).unwrap(),
            publisher_slug: row.get(1).unwrap(),
            slug: row.get(2).unwrap(),
            name: row.get(3).unwrap(),
            description: row.get(4).unwrap(),
            latest_release_id,
            latest_version: row.get(7).unwrap(),
            total_size: row.get::<_, Option<i64>>(8).unwrap().unwrap_or(0) as u64,
            active_seeders,
            updated_at,
        });
    }

    Ok(Json(out))
}

async fn get_game(
    State(state): State<IndexState>,
    AxumPath((publisher, slug)): AxumPath<(String, String)>,
) -> Result<Json<GameDetail>, ApiError> {
    let game_id = format!("{publisher}/{slug}");
    let db = state.db.lock().unwrap();
    let row = db
        .query_row(
            "SELECT g.id, g.publisher_slug, g.slug, g.name, g.description, g.latest_release_id, g.updated_at,
                    r.manifest_json
             FROM games g
             LEFT JOIN releases r ON r.release_id = g.latest_release_id
             WHERE g.id = ?1",
            params![game_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, Option<String>>(7)?,
                ))
            },
        )
        .optional()
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let Some((id, publisher_slug, slug, name, description, latest_release_id, updated_raw, manifest_json)) = row else {
        return Err(ApiError(StatusCode::NOT_FOUND, format!("game `{game_id}` not found")));
    };

    let latest_manifest: Option<ReleaseManifest> = match manifest_json {
        Some(raw) => Some(
            serde_json::from_str(&raw)
                .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
        ),
        None => None,
    };

    let mut swarms = state.swarms.lock().unwrap();
    let active_seeders = latest_release_id
        .as_deref()
        .map(|rid| count_active_peers(&mut swarms, rid, now_unix()))
        .unwrap_or(0);

    let updated_at = DateTime::parse_from_rfc3339(&updated_raw)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now());

    let summary = GameSummary {
        id,
        publisher_slug,
        slug,
        name,
        description,
        latest_version: latest_manifest.as_ref().map(|m| m.unsigned.version.clone()),
        latest_release_id,
        total_size: latest_manifest.as_ref().map(|m| m.unsigned.total_size).unwrap_or(0),
        active_seeders,
        updated_at,
    };

    Ok(Json(GameDetail {
        game: summary,
        latest_manifest,
        webseed_urls: state.webseed_urls(),
    }))
}

async fn get_release(
    State(state): State<IndexState>,
    AxumPath(release_id): AxumPath<String>,
) -> Result<Json<ReleaseManifest>, ApiError> {
    let db = state.db.lock().unwrap();
    let manifest_json: Option<String> = db
        .query_row(
            "SELECT manifest_json FROM releases WHERE release_id = ?1",
            params![release_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let Some(raw) = manifest_json else {
        return Err(ApiError(StatusCode::NOT_FOUND, format!("release `{release_id}` not found")));
    };
    let manifest: ReleaseManifest = serde_json::from_str(&raw)
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(manifest))
}

async fn swarm_announce(
    State(state): State<IndexState>,
    Json(req): Json<SwarmAnnounceRequest>,
) -> Result<Json<SwarmAnnounceResponse>, ApiError> {
    let now = now_unix();
    let mut swarms = state.swarms.lock().unwrap();
    let peers_map = swarms.entry(req.release_id.clone()).or_default();
    prune_expired(peers_map, now);

    if req.seeding {
        peers_map.insert(
            req.endpoint_id.clone(),
            PeerHint {
                endpoint_id: req.endpoint_id.clone(),
                endpoint_addr_json: req.endpoint_addr_json,
                last_seen_unix: now,
            },
        );
    } else {
        peers_map.remove(&req.endpoint_id);
    }

    let peers = peers_map
        .values()
        .filter(|p| p.endpoint_id != req.endpoint_id)
        .take(50)
        .cloned()
        .collect();

    Ok(Json(SwarmAnnounceResponse {
        release_id: req.release_id,
        peers,
        webseed_urls: state.webseed_urls(),
    }))
}

async fn put_webseed_chunk(
    State(state): State<IndexState>,
    AxumPath(hash): AxumPath<String>,
    body: Bytes,
) -> Result<StatusCode, ApiError> {
    validate_blake3_hex(&hash)?;
    let actual = blake3::hash(&body).to_hex().to_string();
    if actual != hash {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            format!("chunk blake3 mismatch: expected {hash}, got {actual}"),
        ));
    }
    let path = state.webseed_dir.join(&hash);
    tokio::fs::write(&path, &body)
        .await
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn get_webseed_chunk(
    State(state): State<IndexState>,
    AxumPath(hash): AxumPath<String>,
) -> Result<Bytes, ApiError> {
    validate_blake3_hex(&hash)?;
    let path = state.webseed_dir.join(&hash);
    match tokio::fs::read(&path).await {
        Ok(bytes) => Ok(Bytes::from(bytes)),
        Err(_) => Err(ApiError(StatusCode::NOT_FOUND, format!("chunk `{hash}` not found"))),
    }
}

fn validate_blake3_hex(hash: &str) -> Result<(), ApiError> {
    if hash.len() != 64 || !hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(ApiError(StatusCode::BAD_REQUEST, "invalid blake3 hex hash".into()));
    }
    Ok(())
}

fn hex_decode_32(raw: &str) -> Result<[u8; 32]> {
    if raw.len() != 64 || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        anyhow::bail!("public key must be 64 hex chars");
    }
    let mut out = [0u8; 32];
    for (i, chunk) in raw.as_bytes().chunks_exact(2).enumerate() {
        let s = std::str::from_utf8(chunk)?;
        out[i] = u8::from_str_radix(s, 16)?;
    }
    Ok(out)
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn prune_expired(peers: &mut HashMap<String, PeerHint>, now: u64) {
    peers.retain(|_, p| now.saturating_sub(p.last_seen_unix) <= PEER_TTL_SECS);
}

fn count_active_peers(
    swarms: &mut HashMap<String, HashMap<String, PeerHint>>,
    release_id: &str,
    now: u64,
) -> usize {
    if let Some(map) = swarms.get_mut(release_id) {
        prune_expired(map, now);
        map.len()
    } else {
        0
    }
}
