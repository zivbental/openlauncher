# OpenLauncher

**Open-source, peer-to-peer game distribution, AI-native publishing, and zero-config multiplayer.**

OpenLauncher is a decentralized indie game launcher and publishing platform built to keep central infrastructure costs near zero. A lightweight central control plane handles discovery, identity, licensing, and peer bootstrapping, while a content-addressed QUIC swarm transfers game builds, patches, shared cross-platform runtimes, and peer-to-peer multiplayer traffic.

---

## Download & Install

Download the latest native desktop installer from **[GitHub Releases](https://github.com/zivbental/openlauncher/releases/latest)**:

- **Windows:** `OpenLauncher_<version>_x64-setup.exe` (NSIS Setup Wizard — adds Start Menu shortcut, Desktop shortcut, and Windows Apps & Features uninstaller) or `.msi`. *(Because preview builds are unsigned, click **More info → Run anyway** if Windows SmartScreen prompts.)*
- **macOS:** `.dmg`
- **Linux:** `.AppImage` / `.deb`

---

## Core Architectural Pillars

| Pillar | Technology & Approach | Purpose |
| :--- | :--- | :--- |
| **Lightweight Control Plane** | Rust (`axum`, `sqlx`), PostgreSQL, Redis/Valkey | Hosts only kilobytes per title: catalog metadata, Ed25519 publisher keys, OAuth/Passkey auth, entitlement leases, and peer bootstrap lists. |
| **Content-Addressed P2P Swarm** | `iroh`, `iroh-blobs` (`bao-tree` BLAKE3), `FastCDC`, HTTP Range Web-Seed | Unpacked file-tree chunking with verified streaming over QUIC, instant delta updates, and optional zero-egress R2/seedbox fallback for cold starts. |
| **Encrypted Paid Swarms & Quarantine** | Convergent `XChaCha20-Poly1305` + `X25519` leases + `ClamAV` / `YARA` / `goblin` | Paid games travel as ciphertext through public swarms and community caches; builds pass an isolated P2P malware scan before listing. |
| **Cross-Platform Packaging & Runtimes** | `openlauncher.toml`, Web/WASM runner, shared Godot/LÖVE blobs, managed `umu`/Proton & Wine | Standardizes manifests, preserves POSIX executable bits across OSes, and deduplicates shared engines and compatibility layers via the swarm. |
| **AI-Native Publishing** | `openlauncher` CLI + `openlauncher mcp` (Model Context Protocol server) | Lets AI coding agents and CI pipelines inspect builds, generate manifests, pack/sign releases, pass quarantine checks, and start seeding autonomously. |
| **Zero-Config P2P Multiplayer** | `iroh` UDP hole-punching, federated relays, `iroh-gossip` lobbies, Virtual LAN + IPC SDK | License-checked lobbies (`LobbyTicket`), NAT traversal with automatic relay fallback, and both zero-code UDP port proxying and native SDK hooks. |

---

## High-Level System Architecture

```mermaid
flowchart TB
    Dev["Developer / AI Agent (CLI & MCP)"]
    Index["Central Index API (axum + Postgres + Redis)"]
    Scanner["Quarantine Scanner Worker (ClamAV + YARA + goblin)"]
    WebSeed["Optional Cold-Start WebSeed (Cloudflare R2 / Seedbox)"]
    Relay["Federated Relay Mesh (iroh-relay)"]
    PlayerA["Player A Desktop Client (Tauri + Rust Daemon)"]
    PlayerB["Player B Desktop Client (Tauri + Rust Daemon)"]

    Dev -- "1. Signed ReleaseManifest & Key Auth" --> Index
    Dev -. "2. P2P Staging Pull (iroh-blobs)" .-> Scanner
    Scanner -- "3. Signed ScanAttestation" --> Index
    Dev -. "4. Optional Encrypted Chunks" .-> WebSeed

    PlayerA -- "5. Catalog, EntitlementLease & LobbyTicket" --> Index
    PlayerB -- "5. Catalog, EntitlementLease & LobbyTicket" --> Index

    PlayerA <== "6. Encrypted Chunks (iroh-blobs) & Lobbies (iroh-gossip)" ==> PlayerB
    PlayerA -. "7. Cold-Start HTTP Range Fallback" .-> WebSeed
    PlayerA <-. "8. Symmetric NAT Relay Fallback" .-> Relay
    PlayerB <-. "8. Symmetric NAT Relay Fallback" .-> Relay
```

---

## Planned Monorepo Layout

OpenLauncher is designed as a **Rust + Tauri v2 + TypeScript** monorepo so the same cryptographic, chunking, networking, and runtime logic powers the desktop launcher, headless seedboxes, developer CLI, and MCP server:

```text
openlauncher/
├── apps/
│   └── desktop/             # Tauri v2 + React/TypeScript desktop launcher UI
├── crates/
│   ├── protocol/            # Manifest schemas, Ed25519 signatures, EntitlementLease, LobbyTicket
│   ├── chunker/             # FastCDC chunking, BLAKE3 trees, convergent XChaCha20-Poly1305 AEAD
│   ├── p2p/                 # Unified iroh Endpoint router: iroh-blobs, iroh-gossip, /openlauncher/mp/1
│   ├── runtime/             # Process runner, POSIX mode repair, sandboxed prefixes, Web/Engine/Compat runtimes
│   ├── daemon/              # Local P2P & runtime daemon (embedded in Tauri or headless seedbox)
│   └── cli/                 # Developer CLI (`openlauncher`) and AI agent MCP server (`openlauncher mcp`)
├── services/
│   ├── index-api/           # Lightweight central control plane (axum + sqlx + PostgreSQL + Redis/Valkey)
│   ├── scanner-worker/      # Ephemeral isolated P2P malware quarantine scanner
│   └── relay/               # Packaged iroh-relay with ticketed admission control
└── docs/
    ├── ARCHITECTURE.md      # Detailed system design, cryptography, protocols, and schemas
    └── ROADMAP.md           # Phased implementation roadmap (v0.1 MVP through v0.4)
```

---

## v0.1 MVP Quickstart

> **Note (Windows + OneDrive workspaces):** Set `CARGO_TARGET_DIR` outside OneDrive (for example `$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\openlauncher-target"`) to avoid file-locking and non-ASCII C-toolchain path issues.

### 1. Start the Lightweight Central Index API
```bash
cargo run -p openlauncher-index-api
```
*(Or via Docker: `docker compose up --build`.)*

### 2. Inspect, Pack, Publish & Seed a Game (Human CLI or AI Agent)
```bash
# Inspect any build directory (e.g. ./dist)
cargo run -p openlauncher-cli -- inspect ./dist

# Generate openlauncher.toml + Ed25519 publisher keypair
cargo run -p openlauncher-cli -- init ./dist --game-id my-studio/my-game --name "My Game"

# Pack (FastCDC + BLAKE3 + Ed25519 signature), upload optional WebSeed fallback, and seed over iroh
cargo run -p openlauncher-cli -- publish ./dist --upload-webseed --seed
```

To expose `inspect_workspace`, `generate_manifest`, `pack_release`, `publish_release`, and `get_swarm_status` directly to an AI coding agent via Model Context Protocol (MCP):
```bash
cargo run -p openlauncher-cli -- mcp
```

### 3. Launch the Desktop Client (Tauri v2 + React)
```bash
cd apps/desktop
npm install
npm run build
cd ../..
cargo run -p openlauncher-desktop-host
```
Or run the headless local P2P daemon (`http://127.0.0.1:45820`) alongside `npm run dev`:
```bash
cargo run -p openlauncher-cli -- daemon
```

---

## Documentation

- **[Architecture Specification](docs/ARCHITECTURE.md)** — Deep dive into the control/data plane split, `iroh` protocol multiplexing, convergent chunk encryption, cross-platform runtime layers, AI MCP publishing workflow, malware quarantine, P2P multiplayer lobbies, and central API/database schemas.
- **[Phased MVP Roadmap](docs/ROADMAP.md)** — Execution plan starting with **v0.1 MVP** (AI publish CLI/MCP + central index + P2P swarm download & launch), followed by **v0.2** (paid encryption, licensing & malware quarantine), **v0.3** (cross-platform runtimes & delta updates), and **v0.4** (P2P multiplayer lobbies & relay mesh).
