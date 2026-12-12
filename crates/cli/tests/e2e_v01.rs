use openlauncher_cli::mcp::McpServer;
use openlauncher_cli::publish_workspace;
use openlauncher_daemon::DaemonHandle;
use openlauncher_index_api::{IndexState, serve};
use openlauncher_p2p::{P2pMode, P2pNode};
use openlauncher_protocol::OpenLauncherConfig;
use serde_json::json;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

#[tokio::test]
async fn e2e_mcp_publish_p2p_download_launch_and_webseed_delta_update() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    // 1. Start in-process Index API on ephemeral port.
    let index_state = IndexState::open(
        root.join("index/index.db"),
        root.join("index/webseed"),
        String::new(),
    )
    .unwrap();
    let (index_addr, _index_handle) = serve(
        index_state,
        SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
    )
    .await
    .unwrap();
    let index_url = format!("http://{index_addr}");

    // 2. Build a realistic sample game directory with executable + 3 MiB deterministic .pak.
    let game_src = root.join("sample-game");
    std::fs::create_dir_all(&game_src).unwrap();

    #[cfg(target_os = "windows")]
    {
        std::fs::write(
            game_src.join("SampleGame.bat"),
            "@echo off\r\necho launched-%OPENLAUNCHER_VERSION% > \"%OPENLAUNCHER_SAVE_DIR%\\launched.txt\"\r\n",
        )
        .unwrap();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let sh_path = game_src.join("sample_game.sh");
        std::fs::write(
            &sh_path,
            "#!/bin/sh\necho launched-$OPENLAUNCHER_VERSION > \"$OPENLAUNCHER_SAVE_DIR/launched.txt\"\n",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&sh_path).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&sh_path, perms).unwrap();
        }
    }

    let mut pak = vec![0u8; 3 * 1024 * 1024];
    let mut state: u64 = 0xfeed_face_cafe_beef;
    for b in &mut pak {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        *b = (state >> 32) as u8;
    }
    std::fs::write(game_src.join("assets.pak"), &pak).unwrap();

    // 3. Exercise MCP JSON-RPC server (tools/list, inspect_workspace, generate_manifest, pack_release).
    let key_path = root.join("keys/pub.json");
    let mcp = McpServer::new(root.join("mcp-data"), key_path.clone(), P2pMode::LocalMinimal);

    let list_resp = mcp
        .handle_line(&json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}).to_string())
        .await
        .unwrap();
    let tools = list_resp["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|t| t["name"] == "publish_release"));

    let inspect_resp = mcp
        .handle_line(
            &json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": {
                    "name": "inspect_workspace",
                    "arguments": { "dir": game_src, "game_id": "indie-lab/sample-game", "name": "Sample Game" }
                }
            })
            .to_string(),
        )
        .await
        .unwrap();
    assert_eq!(inspect_resp["result"]["isError"].as_bool(), None);

    let init_resp = mcp
        .handle_line(
            &json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": {
                    "name": "generate_manifest",
                    "arguments": {
                        "dir": game_src,
                        "game_id": "indie-lab/sample-game",
                        "name": "Sample Game",
                        "key_path": key_path
                    }
                }
            })
            .to_string(),
        )
        .await
        .unwrap();
    assert!(init_resp["result"]["structuredContent"]["config_path"].is_string());

    // 4. Publish v0.1.0 WITHOUT webseed upload so Player MUST fetch 100% via P2P iroh-blobs!
    let pub_p2p = P2pNode::start(&root.join("pub-p2p"), P2pMode::LocalMinimal)
        .await
        .unwrap();
    let pub_v1 = publish_workspace(&game_src, &index_url, &key_path, false, &pub_p2p)
        .await
        .unwrap();
    assert!(!pub_v1.webseed_uploaded);
    assert!(pub_v1.unique_chunks >= 2);

    // 5. Player Daemon discovers, P2P-downloads, verifies, and launches v0.1.0.
    let player = DaemonHandle::start(
        root.join("player-data"),
        index_url.clone(),
        P2pMode::LocalMinimal,
    )
    .await
    .unwrap();

    let catalog = player.fetch_catalog(None).await.unwrap();
    assert_eq!(catalog.len(), 1);
    assert_eq!(catalog[0].id, "indie-lab/sample-game");
    assert_eq!(catalog[0].active_seeders, 1);

    let install_v1 = player
        .install_or_update_game(None, "indie-lab/sample-game", None)
        .await
        .unwrap();
    assert!(install_v1.transfer.p2p_chunks >= 2);
    assert_eq!(install_v1.transfer.webseed_chunks, 0);

    let mut launched = player.launch_game("indie-lab/sample-game").await.unwrap();
    let status = launched.child.wait().await.unwrap();
    assert!(status.success(), "launched sample game failed with {status}");
    let launched_txt = std::fs::read_to_string(launched.save_dir.join("launched.txt")).unwrap();
    assert!(launched_txt.contains("launched-0.1.0"));

    // 6. Patch 4 KiB in assets.pak, bump version to 0.1.1, upload to WebSeed, and kill Publisher P2P seeder!
    for i in 1_500_000..1_504_096 {
        pak[i] ^= 0x5A;
    }
    std::fs::write(game_src.join("assets.pak"), &pak).unwrap();

    let mut cfg = OpenLauncherConfig::load(&game_src.join("openlauncher.toml")).unwrap();
    cfg.game.version = "0.1.1".to_string();
    cfg.save(&game_src.join("openlauncher.toml")).unwrap();

    let pub_v2 = publish_workspace(&game_src, &index_url, &key_path, true, &pub_p2p)
        .await
        .unwrap();
    assert_eq!(pub_v2.version, "0.1.1");

    // Shut down Publisher P2P node so there are ZERO active P2P seeders for v0.1.1.
    pub_p2p.shutdown().await.unwrap();

    let install_v2 = player
        .install_or_update_game(None, "indie-lab/sample-game", None)
        .await
        .unwrap();
    assert_eq!(install_v2.record.version, "0.1.1");
    assert!(
        install_v2.transfer.reused_chunks >= 1,
        "expected FastCDC delta reuse of unchanged chunks"
    );
    assert!(
        install_v2.transfer.webseed_chunks >= 1,
        "expected changed chunks to fall back to HTTP WebSeed when 0 P2P peers exist"
    );

    let installed_pak = std::fs::read(
        std::path::Path::new(&install_v2.record.install_dir).join("assets.pak"),
    )
    .unwrap();
    assert_eq!(installed_pak, pak);
}
