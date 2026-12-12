use crate::{
    DEFAULT_INDEX_URL, default_data_dir, default_key_path, init_workspace, pack_workspace,
    publish_workspace,
};
use anyhow::Result;
use openlauncher_p2p::{P2pMode, P2pNode};
use openlauncher_runtime::inspect_workspace;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::PathBuf;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

#[derive(Debug, Deserialize)]
struct JsonRpcRequest {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Serialize)]
struct JsonRpcResponse {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<JsonRpcError>,
}

#[derive(Debug, Serialize)]
struct JsonRpcError {
    code: i64,
    message: String,
}

pub struct McpServer {
    data_dir: PathBuf,
    default_key_path: PathBuf,
    p2p_mode: P2pMode,
}

impl McpServer {
    pub fn new(data_dir: PathBuf, default_key_path: PathBuf, p2p_mode: P2pMode) -> Self {
        Self {
            data_dir,
            default_key_path,
            p2p_mode,
        }
    }

    pub async fn handle_line(&self, line: &str) -> Option<Value> {
        let req: JsonRpcRequest = match serde_json::from_str(line) {
            Ok(r) => r,
            Err(err) => {
                return Some(
                    serde_json::to_value(JsonRpcResponse {
                        jsonrpc: "2.0",
                        id: Value::Null,
                        result: None,
                        error: Some(JsonRpcError {
                            code: -32700,
                            message: format!("parse error: {err}"),
                        }),
                    })
                    .unwrap(),
                );
            }
        };

        // Notifications have no `id` and expect no response.
        let id = match req.id {
            Some(id) => id,
            None => return None,
        };

        let resp = match req.method.as_str() {
            "initialize" => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({
                    "protocolVersion": "2024-11-05",
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": "openlauncher-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                })),
                error: None,
            },
            "ping" => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({})),
                error: None,
            },
            "tools/list" => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({ "tools": tool_definitions() })),
                error: None,
            },
            "tools/call" => match self.call_tool(req.params).await {
                Ok(val) => JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: Some(val),
                    error: None,
                },
                Err(err) => JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: Some(json!({
                        "isError": true,
                        "content": [{ "type": "text", "text": format!("{err:#}") }]
                    })),
                    error: None,
                },
            },
            other => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: None,
                error: Some(JsonRpcError {
                    code: -32601,
                    message: format!("method `{other}` not found"),
                }),
            },
        };

        Some(serde_json::to_value(resp).unwrap())
    }

    async fn call_tool(&self, params: Value) -> Result<Value> {
        let name = params
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("missing tool `name`"))?;
        let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));

        let structured = match name {
            "inspect_workspace" => {
                let dir = PathBuf::from(
                    args.get("dir").and_then(|v| v.as_str()).unwrap_or("."),
                );
                let game_id = args.get("game_id").and_then(|v| v.as_str());
                let title = args.get("name").and_then(|v| v.as_str());
                let report = inspect_workspace(&dir, game_id, title)?;
                serde_json::to_value(report)?
            }
            "generate_manifest" => {
                let dir = PathBuf::from(
                    args.get("dir").and_then(|v| v.as_str()).unwrap_or("."),
                );
                let game_id = args.get("game_id").and_then(|v| v.as_str());
                let title = args.get("name").and_then(|v| v.as_str());
                let key_path = args
                    .get("key_path")
                    .and_then(|v| v.as_str())
                    .map(PathBuf::from)
                    .unwrap_or_else(|| self.default_key_path.clone());
                let (cfg, cfg_path, pubkey) = init_workspace(&dir, game_id, title, &key_path)?;
                json!({
                    "config_path": cfg_path,
                    "publisher_pubkey_hex": pubkey,
                    "config": cfg
                })
            }
            "pack_release" => {
                let dir = PathBuf::from(
                    args.get("dir").and_then(|v| v.as_str()).unwrap_or("."),
                );
                let key_path = args
                    .get("key_path")
                    .and_then(|v| v.as_str())
                    .map(PathBuf::from)
                    .unwrap_or_else(|| self.default_key_path.clone());
                let summary = pack_workspace(&dir, &key_path, None).await?;
                json!({
                    "manifest_path": summary.manifest_path,
                    "release_id": summary.manifest.unsigned.release_id,
                    "game_id": summary.manifest.unsigned.game_id,
                    "version": summary.manifest.unsigned.version,
                    "total_size": summary.manifest.unsigned.total_size,
                    "unique_chunks": summary.manifest.unsigned.unique_chunk_count,
                    "hash_seq_root": summary.manifest.unsigned.hash_seq_root,
                })
            }
            "publish_release" => {
                let dir = PathBuf::from(
                    args.get("dir").and_then(|v| v.as_str()).unwrap_or("."),
                );
                let index_url = args
                    .get("index_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or(DEFAULT_INDEX_URL);
                let upload_webseed = args
                    .get("upload_webseed")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let key_path = args
                    .get("key_path")
                    .and_then(|v| v.as_str())
                    .map(PathBuf::from)
                    .unwrap_or_else(|| self.default_key_path.clone());

                let p2p = P2pNode::start(&self.data_dir.join("mcp-p2p"), self.p2p_mode).await?;
                let res = publish_workspace(&dir, index_url, &key_path, upload_webseed, &p2p).await;
                let _ = p2p.shutdown().await;
                serde_json::to_value(res?)?
            }
            "get_swarm_status" => {
                let index_url = args
                    .get("index_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or(DEFAULT_INDEX_URL)
                    .trim_end_matches('/');
                let client = reqwest::Client::new();
                if let Some(game_id) = args.get("game_id").and_then(|v| v.as_str()) {
                    let (pub_slug, slug) = openlauncher_protocol::parse_game_id(game_id)?;
                    let detail: Value = client
                        .get(format!("{index_url}/v1/games/{pub_slug}/{slug}"))
                        .send()
                        .await?
                        .error_for_status()?
                        .json()
                        .await?;
                    detail
                } else {
                    let list: Value = client
                        .get(format!("{index_url}/v1/games"))
                        .send()
                        .await?
                        .error_for_status()?
                        .json()
                        .await?;
                    json!({ "games": list })
                }
            }
            unknown => anyhow::bail!("unknown MCP tool `{unknown}`"),
        };

        Ok(json!({
            "content": [{
                "type": "text",
                "text": serde_json::to_string_pretty(&structured)?
            }],
            "structuredContent": structured
        }))
    }
}

pub async fn run_mcp_stdio(p2p_mode: P2pMode) -> Result<()> {
    let server = McpServer::new(default_data_dir(), default_key_path(), p2p_mode);
    let stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();
    let mut lines = BufReader::new(stdin).lines();

    while let Some(line) = lines.next_line().await? {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(reply) = server.handle_line(trimmed).await {
            let mut encoded = serde_json::to_string(&reply)?;
            encoded.push('\n');
            stdout.write_all(encoded.as_bytes()).await?;
            stdout.flush().await?;
        }
    }
    Ok(())
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "inspect_workspace",
            "description": "Inspect a game build directory to detect engine, executables, file count, and suggested openlauncher.toml.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dir": { "type": "string", "description": "Path to the build directory" },
                    "game_id": { "type": "string", "description": "Optional <publisher>/<slug> identifier" },
                    "name": { "type": "string", "description": "Optional game display title" }
                },
                "required": ["dir"]
            }
        },
        {
            "name": "generate_manifest",
            "description": "Generate openlauncher.toml and create/load an Ed25519 publisher signing key.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dir": { "type": "string" },
                    "game_id": { "type": "string" },
                    "name": { "type": "string" },
                    "key_path": { "type": "string" }
                },
                "required": ["dir"]
            }
        },
        {
            "name": "pack_release",
            "description": "Chunk build files with FastCDC + BLAKE3 and sign ReleaseManifest with Ed25519.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dir": { "type": "string" },
                    "key_path": { "type": "string" }
                },
                "required": ["dir"]
            }
        },
        {
            "name": "publish_release",
            "description": "Pack, sign, upload optional cold-start webseed chunks, register on index-api, and announce on P2P swarm.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dir": { "type": "string" },
                    "index_url": { "type": "string" },
                    "key_path": { "type": "string" },
                    "upload_webseed": { "type": "boolean" }
                },
                "required": ["dir"]
            }
        },
        {
            "name": "get_swarm_status",
            "description": "Query active catalog and P2P swarm seeder count from index-api.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "index_url": { "type": "string" },
                    "game_id": { "type": "string" }
                }
            }
        }
    ])
}
