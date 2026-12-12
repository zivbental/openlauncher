# OpenLauncher Phased MVP Roadmap

This roadmap breaks OpenLauncher into four focused, shippable milestones—prioritizing the **AI publish CLI/MCP + central index + P2P swarm download & launch** loop first in **v0.1**, then layering security/paid monetization (**v0.2**), cross-platform runtimes & delta patching (**v0.3**), and P2P multiplayer (**v0.4**).

---

## Milestone Overview

| Phase | Target | Primary Focus | Key Crates / Services | Exit Outcome |
| :--- | :--- | :--- | :--- | :--- |
| **Phase 1: v0.1 MVP** | Core Publish-to-Play Loop | AI publish CLI/MCP, central index, unencrypted FastCDC + `iroh-blobs` P2P download, desktop launcher | `protocol`, `chunker`, `p2p`, `runtime` (native), `daemon`, `cli`, `apps/desktop`, `services/index-api` | An AI agent packs, signs, publishes, and seeds a game; a second machine discovers, P2P-downloads, verifies, and launches it. |
| **Phase 2: v0.2** | Security, Paid Swarms & Quarantine | Convergent `XChaCha20-Poly1305` encryption, `EntitlementLease`, payments, `scanner-worker` | `chunker`, `protocol`, `daemon`, `index-api`, `services/scanner-worker` | Paid games travel as encrypted chunks in public swarms; every release passes automated P2P malware scanning before listing. |
| **Phase 3: v0.3** | Cross-Platform Runtimes & Delta Patching | Cross-version chunk diffing, release channels, Web/WASM runner, shared Godot/LÖVE & Wine/Proton blobs | `chunker`, `runtime`, `daemon`, `apps/desktop`, `cli` | Small patches download only changed FastCDC chunks; Windows/Web/Engine builds launch transparently across Win/Mac/Linux. |
| **Phase 4: v0.4** | P2P Multiplayer & Relay Mesh | `iroh-gossip` lobbies, `LobbyTicket`, `/openlauncher/mp/1`, Virtual LAN proxy, IPC SDK, federated relays | `p2p`, `protocol`, `daemon`, `index-api`, `services/relay` | Players join license-verified lobbies and play P2P over hole-punched QUIC or federated relays without port forwarding. |

---

## Phase 1: v0.1 MVP — Core AI Publish-to-Play Loop (Immediate Focus)

**Goal:** Prove the entire end-to-end developer/AI-to-player distribution loop with real P2P QUIC transfers, cryptographic verification, and native execution—without blocking on payments, AV quarantine infrastructure, or Wine/Proton wrappers.

### 1.1 Workspace & Shared Protocol (`crates/protocol`, `crates/chunker`)
- Initialize Cargo workspace + `pnpm`/Tauri v2 frontend workspace.
- Implement `openlauncher.toml` parser and validator (`crates/protocol`).
- Define `ReleaseManifest` v1 schema and Ed25519 key generation/signing/verification.
- Implement deterministic directory walker (preserving relative paths and POSIX `executable` flag) + `FastCDC` (`256 KiB` min / `1 MiB` avg / `4 MiB` max) + `BLAKE3` hashing (`crates/chunker`).

### 1.2 P2P Swarm & Local Daemon (`crates/p2p`, `crates/daemon`, `crates/runtime`)
- Spin up `iroh::Endpoint` with `Router` hosting `iroh-blobs` (`FsStore`) and `iroh-gossip` (`crates/p2p`).
- Implement hybrid download scheduler: dial peers from `index-api` bootstrap list + `iroh-gossip` PEX, with optional HTTP byte-range Web-Seed fallback.
- Build `crates/daemon` with SQLite install/state store, seeding lifecycle management, and local JSON-RPC/HTTP API for both Tauri UI and CLI.
- Implement `native` launch profile in `crates/runtime`: atomic staging extraction, `plaintext_blake3` file verification, `chmod 0755` executable restoration on macOS/Linux, and child process tracking.

### 1.3 Lightweight Index API (`services/index-api`)
- Build `axum` REST service backed by PostgreSQL (`sqlx` migrations) and Redis/Valkey.
- Implement publisher registration, API token auth, Ed25519 publisher key storage, game/release CRUD, and `/v1/swarm/announce` (90-second TTL Redis peer sets).
- Provide a single `docker-compose.yml` for local development (PostgreSQL + Valkey + MinIO/R2-compatible Web-Seed + local `iroh-relay`).

### 1.4 AI Publishing CLI & MCP Server (`crates/cli`)
- Implement CLI commands:
  - `openlauncher inspect [dir] --json` (detects entrypoint executables & target OS/arch)
  - `openlauncher init` (generates `openlauncher.toml` + Ed25519 keypair)
  - `openlauncher pack` (chunks build into local `iroh-blobs` store & signs manifest)
  - `openlauncher publish` (registers release on `index-api`, optionally pushes Web-Seed blobs, starts seeding)
  - `openlauncher seed <game_id>` (headless seeder mode)
- Implement `openlauncher mcp` (stdio MCP server) exposing `inspect_workspace`, `generate_manifest`, `pack_release`, and `publish_and_verify` with structured JSON errors for autonomous AI agents.

### 1.5 Desktop Launcher MVP (`apps/desktop`)
- Build Tauri v2 + React/TypeScript shell wired to the embedded `daemon`:
  - **Catalog / Store view:** Browse published games, read verified publisher badge & release version.
  - **Downloads view:** Live P2P transfer speed, active peer count, `bao-tree` verification progress, and pause/seeding toggle.
  - **Library view:** Installed games, disk usage, uninstall, and **1-Click Launch**.

### 1.6 Explicit v0.1 Non-Goals (Deferred to v0.2–v0.4)
- No chunk encryption or paid checkout (v0.1 distributes free/open builds).
- No full ClamAV/YARA quarantine cluster (v0.1 enforces publisher allowlist/API keys + strict path-traversal rejection).
- No Wine/Proton compatibility layers or shared engine runtime downloads.
- No multiplayer lobbies or Virtual LAN proxy.

### 1.7 v0.1 End-to-End Acceptance Criteria
1. Start local `docker-compose` stack (`index-api`, Postgres, Valkey, local `iroh-relay`).
2. Run an AI agent (or script) calling `openlauncher mcp` against a sample game directory to inspect, pack, sign, publish, and seed `v0.1.0`.
3. Launch two isolated desktop/daemon instances (Publisher Seeder + Player Client with Web-Seed disabled to force P2P).
4. Player Client discovers the game in Catalog, downloads chunks over `iroh-blobs`, verifies Ed25519 `publisher_signature` and `BLAKE3` hashes, restores POSIX permissions (on Unix), and launches the game binary cleanly.
5. Kill the Publisher Seeder mid-download with Web-Seed enabled to confirm seamless HTTP range fallback and automatic resumption of P2P seeding by the Player Client.

---

## Phase 2: v0.2 — Encrypted Paid Swarms, Licensing & Malware Quarantine

**Goal:** Enable commercial indie monetization and public safety without centralizing distribution bandwidth.

- **Convergent Chunk Encryption:** Implement `depot-aead` (`XChaCha20-Poly1305` keyed via `BLAKE3_derive_key(depot_master_key || H_p)`) in `crates/chunker`.
- **Entitlement & Offline Leases:** Add `POST /v1/entitlements/{game_id}/lease` with `X25519` key sealing and OS keyring caching (7-day offline grace period) in `crates/daemon`.
- **Identity & Payments:** Add OAuth2/Passkey user login, Stripe / LemonSqueezy checkout + webhook entitlement issuance, and publisher payout accounting in `services/index-api`.
- **Automated Quarantine (`services/scanner-worker`):**
  - Ephemeral sandboxed worker pulling staged releases directly via `iroh-blobs`.
  - Integrate `ClamAV`, `YARA` infostealer rules, `goblin` PE/ELF/Mach-O structural checks, and SHA-256 hash-only threat-intel lookup.
  - Require signed `ScanAttestation` before any release transitions from `staged` to `published`.

---

## Phase 3: v0.3 — Cross-Platform Runtimes & Smart Delta Patching

**Goal:** Slash patch bandwidth and let solo developers ship once across Windows, macOS, and Linux.

- **Smart Delta Patching:** Implement cross-version chunk diffing in `crates/daemon` against installed manifests + CoW/hardlink atomic staging, plus `stable`/`beta`/`nightly` channel switching and instant rollback.
- **Built-in `web` Runtime:** Chromeless Tauri HTML5/WASM/WebGPU game window with Gamepad API and sandboxed local save bridge.
- **Shared Engine Runtimes:** Publish versioned `runtime/godot-*` and `runtime/love-*` blobs on the swarm so games share deduplicated engine binaries.
- **Managed `compat-win` Layer:** Integrate `umu-launcher` / Proton-GE on Linux and managed Wine on macOS as P2P-fetched runtime blobs with isolated per-game prefixes and save-directory normalization.

---

## Phase 4: v0.4 — Built-in P2P Multiplayer Lobbies & Relay Mesh

**Goal:** Provide drop-in, zero-config P2P multiplayer for indie games.

- **Lobby Protocol & Directory:** Redis-backed matchmaking directory on `index-api` + real-time room state/chat/host migration over `iroh-gossip` + Ed25519-signed `LobbyTicket` license enforcement.
- **`/openlauncher/mp/1` Transport:** Expose unreliable QUIC `DATAGRAM` channels and reliable QUIC streams over the daemon's `iroh` endpoint.
- **Zero-Code Virtual LAN Proxy:** Loopback UDP socket forwarder configured via `openlauncher.toml` (`virtual_ports`), enabling existing LAN games to work over the internet with zero code changes.
- **Local IPC SDK:** Ship Unix socket / Windows Named Pipe protocol + lightweight bindings for Rust, C (`openlauncher.h`), GDScript, C#, and TypeScript.
- **Federated Relay Network (`services/relay`):** Release containerized `openlauncher-relay` with ticketed admission control and automatic latency-based region selection.

---

## Architectural Risks & Mitigations

| Risk | Impact | Mitigation |
| :--- | :--- | :--- |
| **Cold-Start Dead Swarms** | New or niche games have 0 active seeders, stalling downloads. | Hybrid `iroh-blobs` + zero-egress R2 HTTP range Web-Seed fallback + ultra-lightweight `openlauncher seed` Docker container for creators. |
| **Strict Symmetric NAT / CGNAT** | Direct UDP hole-punching fails for ~10–20% of residential/mobile peers. | Built-in `iroh` automatic fallback to federated `openlauncher-relay` nodes with seamless upgrade to direct QUIC if hole-punching succeeds later. |
| **AV False Positives on Indie/AI Binaries** | Newly compiled indie executables trigger heuristic flags. | Combine multiple signals (`ClamAV` + `YARA` + `goblin` structural checks), support `quarantined` manual review with transparent scan reports, and hash-only external lookups. |
| **OS Gatekeeper / SmartScreen Friction** | Players see scary OS warnings on unsigned indie binaries. | Launcher verifies `publisher_signature` + `ScanAttestation` before execution and supports optional studio Authenticode/Notarization hooks in `openlauncher publish`. |
| **Malicious Peers Poisoning Chunks** | Bad peers send corrupt bytes to stall downloads or inject payloads. | `iroh-blobs` (`bao-tree`) verifies every 1 KiB leaf slice on the fly against `BLAKE3` hashes, dropping and banning corrupt peers immediately. |
