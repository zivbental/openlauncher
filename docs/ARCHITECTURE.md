# OpenLauncher Architecture Specification

This document defines the end-to-end technical architecture for **OpenLauncher**: a Rust + Tauri v2 + TypeScript platform for peer-to-peer game distribution, AI-assisted publishing, cross-platform runtime management, automated malware quarantine, and zero-config P2P multiplayer.

---

## 1. Architectural Principles & Control/Data Plane Split

OpenLauncher keeps central server operating costs minimal by enforcing a strict boundary between the **Control Plane** and the **Data Plane**:

1. **Control Plane (`services/index-api`) handles kilobytes, never gigabytes.**
   - Catalog metadata, full-text search, publisher identity/Ed25519 keys, OAuth2/Passkey authentication, payment webhook state, wrapped 32-byte depot keys, peer bootstrap hints, and matchmaking directory records.
2. **Data Plane (`iroh` Swarm + Optional Zero-Egress Web-Seeds + Federated Relays) handles gigabytes and real-time packets.**
   - Game assets, patches, shared cross-platform runtimes, malware scanner pulls, lobby state broadcasts, and multiplayer game traffic flow peer-to-peer over QUIC (`iroh`).
3. **Cryptographic Verification Over Network Trust.**
   - Players never trust a peer, relay, or HTTP mirror implicitly. Every chunk is verified slice-by-slice against its BLAKE3 tree (`bao-tree`), every release is verified against the publisher's Ed25519 signature, and every release carries a signed `ScanAttestation` from the quarantine pipeline.

```mermaid
flowchart LR
    subgraph ControlPlane["Control Plane (Kilobytes / Low-Cost API)"]
        API["index-api (axum)"]
        PG[("PostgreSQL (Catalog, Keys, Licenses)")]
        Redis[("Redis/Valkey (Peer Lists, Lobbies, Relays)")]
        API --- PG
        API --- Redis
    end

    subgraph Publishing["Publishing & Security"]
        Agent["AI Agent / Developer CLI (openlauncher)"]
        Scan["scanner-worker (Isolated Sandbox)"]
    end

    subgraph DataPlane["Data Plane (Gigabytes & Real-Time Packets)"]
        Swarm["iroh Swarm (iroh-blobs + iroh-gossip + /openlauncher/mp/1)"]
        R2["Zero-Egress WebSeed (R2 / Community Seedbox)"]
        Relays["Federated Relay Mesh (iroh-relay)"]
        Clients["Player Launchers (Tauri + Daemon)"]
    end

    Agent -- "Publish Manifest & Metadata" --> API
    Agent -- "Direct P2P Staging Pull" --> Scan
    Scan -- "Signed ScanAttestation" --> API
    Agent -. "Optional Cold-Start Mirror" .-> R2

    Clients -- "Auth, Leases, LobbyTickets, Bootstrap" --> API
    Clients <== "P2P Chunks, Lobbies & Game Traffic" ==> Swarm
    Clients -. "HTTP Range Fallback" .-> R2
    Clients <-. "Encrypted Relay Fallback" .-> Relays
```

---

## 2. Monorepo & Rust Crate Dependency Graph

Sharing one Rust workspace guarantees identical manifest parsing, chunk hashing, encryption, and QUIC protocol behavior across the desktop app, CLI, MCP server, seedboxes, and backend services.

| Crate / App | Role |
| :--- | :--- |
| `crates/protocol` | Pure data structures and cryptography: `openlauncher.toml` schema, `ReleaseManifest`, `ScanAttestation`, `EntitlementLease`, `LobbyTicket`, and Ed25519/X25519 helpers. Zero I/O dependencies. |
| `crates/chunker` | Directory tree walker, POSIX/Windows metadata normalization, `FastCDC` splitter, `BLAKE3` hashing, convergent `XChaCha20-Poly1305` chunk encryption/decryption, and delta file reconstruction. |
| `crates/p2p` | Unified `iroh::Endpoint` + ALPN `Router` hosting `iroh-blobs` (`FsStore`), `iroh-gossip` (swarm PEX & lobbies), `/openlauncher/mp/1` multiplayer transport, Virtual LAN UDP proxy, and HTTP range Web-Seed client. |
| `crates/runtime` | Cross-platform launcher engine: `chmod 0755` repair, per-game isolated save/prefix directories, Web/WASM Tauri runner, shared Godot/LÖVE runtime resolver, and Linux/macOS Windows-compatibility (`umu`/Proton & Wine) adapters. |
| `crates/daemon` | Orchestrates local state (SQLite library index, OS keyring lease cache, active downloads, seeding quotas, child process monitoring, local IPC/JSON-RPC server). Embedded in Tauri or run standalone (`openlauncher-daemon`). |
| `crates/cli` | Developer CLI (`inspect`, `init`, `pack`, `publish`, `seed`) and `openlauncher mcp` server exposing structured tools to AI coding agents. |
| `apps/desktop` | Tauri v2 shell + TypeScript/React frontend communicating with the embedded `daemon` via Tauri commands and event streams. |
| `services/index-api` | Stateless Rust `axum` HTTP/WebSocket control plane backed by PostgreSQL and Redis/Valkey. |
| `services/scanner-worker` | Ephemeral sandboxed worker pulling staged builds over `iroh-blobs` and running static/AV/heuristic analysis. |
| `services/relay` | Hardened `iroh-relay` binary with `index-api` admission ticket verification and heartbeat registration. |

```mermaid
flowchart BT
    Proto["crates/protocol"]
    Chunk["crates/chunker"]
    P2P["crates/p2p"]
    RT["crates/runtime"]
    Daemon["crates/daemon"]
    CLI["crates/cli (CLI + MCP)"]
    Desktop["apps/desktop (Tauri v2)"]
    Index["services/index-api"]
    Scanner["services/scanner-worker"]

    Chunk --> Proto
    P2P --> Proto
    RT --> Proto
    Daemon --> Chunk
    Daemon --> P2P
    Daemon --> RT
    CLI --> Daemon
    Desktop --> Daemon
    Index --> Proto
    Scanner --> Proto
    Scanner --> Chunk
    Scanner --> P2P
```

---

## 3. Content-Addressed P2P Distribution & Delta Patching

### 3.1 Why Unpacked Files + FastCDC Beat Archives & BitTorrent v1 Pieces
Traditional launchers or raw `.torrent` distributions suffer from two major inefficiencies:
1. **Archive breaks deduplication:** Zipping or tarring a build causes minor asset edits to cascade across compressed byte streams, forcing multi-gigabyte re-downloads for small patches.
2. **Fixed-size boundary shifting:** BitTorrent's fixed-size pieces shift out of alignment whenever bytes are inserted or removed inside a large `.pak` or executable, invalidating every subsequent piece hash.

OpenLauncher chunks **unpacked build files individually** using **FastCDC** (Content-Defined Chunking):

1. **Tree Walk & Normalization:** Walk the build directory deterministically (sorted UTF-8 relative paths), recording `path`, `size`, `executable` flag, and `plaintext_blake3`.
2. **Content-Defined Chunking:**
   - Files `< 256 KiB` are stored as a single chunk (or bundled into a small-file pack blob when a title has thousands of tiny files to avoid per-file HTTP/blob overhead).
   - Files `>= 256 KiB` are split via `FastCDC` (`min = 256 KiB`, `avg = 1 MiB`, `max = 4 MiB`).
3. **Verified Streaming (`iroh-blobs` + `bao-tree`):**
   - Each chunk blob is indexed by its 32-byte `BLAKE3` hash and grouped into an `iroh-blobs` `HashSeq` collection.
   - Over QUIC, `bao-tree` streams 1 KiB verified leaf slices incrementally. If a malicious or buggy peer sends a corrupted byte, the receiver detects the mismatch within 1 KiB, drops the slice immediately, and blacklists that peer's `EndpointId`.

### 3.2 Delta Updates
When updating a game from `v1.0.0` to `v1.1.0`:
1. The daemon downloads only the new signed `ReleaseManifest` (~10–200 KB).
2. It compares the new manifest's chunk list against chunks already cached in the local `iroh-blobs` store (and optionally hashes unchanged files in the existing install directory).
3. Only missing chunk hashes are requested from the swarm.
4. Files are reconstructed atomically into a staging directory (`staging/<release_id>/`) using reflinks/hardlinks (`CoW` where supported on APFS/Btrfs/ReFS) for unchanged files, then swapped into place once every file verifies against its `plaintext_blake3`.

### 3.3 Cold-Start & Long-Tail Seeding Strategy
Pure P2P fails when an obscure indie game has zero active peers at 3 AM. OpenLauncher solves the cold-start problem with a **Hybrid Swarm + Zero-Egress Web-Seed** model:

1. **Swarm Discovery:** Upon starting a download, the daemon queries `POST /v1/swarm/announce` on `index-api` to obtain an initial set of active `EndpointId`s (stored in Redis with a 90-second TTL) and joins the `iroh-gossip` topic `blake3("swarm:" || release_id)` for live Peer Exchange (PEX).
2. **Developer / Community Seedboxes:** Developers can run `openlauncher seed <game_id>` (or a lightweight Docker container) as a headless `iroh` peer that stays permanently online with minimal RAM.
3. **Zero-Egress Web-Seed Fallback:** Publishers (or the platform tier) can optionally push encrypted chunk blobs to an S3-compatible zero-egress bucket (e.g., Cloudflare R2) keyed by `/chunks/<outer_blake3_hex>`.
   - The client always prioritizes `iroh-blobs` P2P peers first.
   - If active seeder throughput falls below a configurable floor (or `active_peers == 0`), the client fetches missing chunks via signed HTTP range requests from the Web-Seed, then **immediately re-seeds those chunks to the P2P swarm**.

---

## 4. Encrypted Paid Swarms, Licensing & Threat Model

For paid titles, OpenLauncher uses **Convergent Depot-Scoped AEAD Encryption** so that encrypted chunks remain deduplicable across versions and safe to store on untrusted peers and public buckets.

### 4.1 Convergent Depot-Scoped Encryption (`XChaCha20-Poly1305`)
Each paid game depot has a random 256-bit `depot_master_key` stored envelope-encrypted on `index-api`. During `openlauncher pack`:

1. Compute the plaintext chunk hash:
   $$H_p = \text{BLAKE3}(\text{chunk\_bytes})$$
2. Derive a deterministic per-chunk key and 192-bit nonce scoped to `depot_master_key`:
   $$K_c = \text{BLAKE3\_derive\_key}(\text{"openlauncher.chunk.key.v1"}, \text{depot\_master\_key} \parallel H_p)$$
   $$N_c = \text{BLAKE3\_derive\_key}(\text{"openlauncher.chunk.nonce.v1"}, \text{depot\_master\_key} \parallel H_p)[0..24]$$
3. Encrypt with `XChaCha20-Poly1305` using `game_id || H_p` as Associated Authenticated Data (AAD) to produce ciphertext chunk $C$.
4. Compute the outer swarm hash:
   $$H_c = \text{BLAKE3}(C)$$

**Security & Engineering Properties:**
- **Delta updates still work:** Identical plaintext chunks across `v1.0` and `v1.1` under the same `depot_master_key` yield the exact same $C$ and $H_c$, preserving P2P deduplication and delta patching.
- **Blind swarm & blind Web-Seeds:** Peers, seedboxes, and R2 mirrors verify $H_c$ via `bao-tree` and serve ciphertext without ever possessing `depot_master_key` or $K_c$.
- **Cross-game unlinkability:** Scoping the KDF to `depot_master_key` prevents cross-publisher confirmation-of-a-file attacks (an adversary cannot tell whether two different paid games share common engine assets).
- **Zero-copy integrity:** After decrypting $C$ locally, the client asserts the output matches $H_p$ before writing to disk.

### 4.2 Entitlement & Key Unwrap Flow

```mermaid
sequenceDiagram
    participant Client as Player Daemon
    participant Keyring as OS Keyring
    participant API as index-api
    participant Swarm as iroh Swarm / WebSeed

    Client->>Swarm: Fetch ciphertext chunks (indexed by H_c)
    Swarm-->>Client: Verified ciphertext chunks C (bao-tree)

    Client->>Client: Generate ephemeral X25519 keypair (sk_e, pk_e)
    Client->>API: POST /v1/entitlements/{game_id}/lease (JWT + pk_e)
    API->>API: Verify active license (not refunded/revoked)
    API-->>Client: EntitlementLease (depot_master_key sealed to pk_e, exp=+7d, sig_api)

    Client->>Client: Unseal depot_master_key using sk_e
    Client->>Keyring: Cache sealed lease for offline play (until exp)
    Client->>Client: Derive (K_c, N_c) per H_p and decrypt C -> plaintext game files
```

### 4.3 Threat Model & Honest Boundaries
- **What this protects against:** Unlicensed scraping of public P2P swarms or object storage buckets; unauthorized access to online lobbies (enforced via short-lived `LobbyTicket` signatures); malicious peers injecting Trojanized chunks (`bao-tree` + `publisher_signature`).
- **What this intentionally does NOT attempt:** Invasive kernel anti-cheat or anti-tamper DRM. Once a legitimate buyer decrypts a single-player binary locally, they possess the plaintext on disk (identical to Steam/GOG builds). Online piracy is countered through cryptographic `LobbyTicket` verification, while leaked staging keys can be rotated cleanly on the next depot update.

---

## 5. Standardized Cross-Platform Packaging & Runtime Layer

Creators should not have to maintain complex installers or learn platform-specific packaging quirks to ship across Windows, macOS, and Linux.

### 5.1 Developer Manifest (`openlauncher.toml`)
```toml
[game]
id = "studio-slug/neon-drifter"
name = "Neon Drifter"
version = "0.4.2"
channel = "stable" # stable | beta | nightly

[build]
root = "./dist"
ignore = ["**/*.pdb", "**/.DS_Store", "**/Thumbs.db"]
encryption = "depot-aead" # none | depot-aead

[runtime]
# Profiles: "native" | "web" | "engine-runtime" | "compat-win"
profile = "native"
allow_compat_fallback = true # Run windows-x86_64 via Proton/Wine on Linux/macOS if native target is absent

[targets.windows-x86_64]
entrypoint = "NeonDrifter.exe"
args = []

[targets.linux-x86_64]
entrypoint = "NeonDrifter.x86_64"
executable = true

[targets.macos-aarch64]
entrypoint = "NeonDrifter.app/Contents/MacOS/NeonDrifter"
executable = true

[multiplayer]
mode = "virtual-lan" # none | virtual-lan | sdk
virtual_ports = [7777]
max_players = 8
```

### 5.2 Signed `ReleaseManifest`
`openlauncher pack` compiles `openlauncher.toml` + the scanned file tree into an immutable `ReleaseManifest` (canonical JSON/CBOR) containing:
- `release_id`, `game_id`, `version`, `channel`, `created_at`
- `targets`: per-platform entrypoint, runtime profile, runtime dependency ref (e.g., `runtime/godot-4.4@blake3:...`)
- `files`: list of `{ path, size, executable, plaintext_blake3, encrypted, chunks: [{ plaintext_blake3, cipher_blake3, size }] }`
- `hash_seq_root`: root `iroh-blobs` `HashSeq` identifier
- `publisher_key_id` + `publisher_signature` (Ed25519 over canonical manifest bytes)

### 5.3 Four Managed Execution Runtime Profiles (`crates/runtime`)
1. **`native`:** Launches OS-native binaries directly. Crucially, `crates/runtime` applies `executable: true` metadata (`chmod 0755`) on POSIX systems regardless of whether the developer packed the build on Windows, eliminating the classic broken-permissions bug.
2. **`web`:** Runs HTML5 / WebAssembly / WebGPU exports inside an isolated, chromeless Tauri game window with Gamepad API support, pointer lock, and a bridged local save directory—giving indie creators true write-once-run-everywhere distribution.
3. **`engine-runtime`:** Developers upload only their lightweight game pack (e.g., `.pck`, `.love`, `.jar`) while referencing a pinned **Shared Runtime Package** (`runtime/godot-4.4`, `runtime/love-11.5`). Players fetch each shared runtime once via `iroh-blobs` and share it across their entire library.
4. **`compat-win`:** If a creator only builds `windows-x86_64`, Linux players seamlessly run it via a P2P-distributed `umu-launcher` / Proton-GE runtime blob and macOS players via a managed Wine/GPTK runtime blob, each inside an isolated per-game prefix (`prefixes/<game_id>/`) with unified cloud/local save mapping.

---

## 6. AI Deployment Agent & Autonomous Publishing Pipeline

OpenLauncher treats AI coding agents as first-class publishers alongside human developers.

### 6.1 Developer CLI (`openlauncher`)
- `openlauncher inspect [dir] --json` — Autodetects game engine (Godot, Unity, Unreal, Bevy, LÖVE, Web/WASM), candidate entrypoints, missing shared libraries/runtimes, icon assets, and estimated delta reuse against the currently published release.
- `openlauncher init` — Scaffolds `openlauncher.toml` from inspection output and generates or links a local Ed25519 publisher keypair (stored in OS keyring or encrypted keyfile).
- `openlauncher pack` — Strips unwanted files, normalizes paths/permissions, runs FastCDC + optional `depot-aead` encryption, writes blobs to the local daemon's `iroh-blobs` store, and produces a signed `ReleaseManifest`.
- `openlauncher publish [--channel stable] [--seed] [--webseed-upload]` — Registers the signed manifest with `index-api`, keeps the local daemon seeding for the quarantine scanner pull, optionally uploads encrypted chunks to R2, and waits/polls for `ScanAttestation` approval.

### 6.2 Built-in MCP Server (`openlauncher mcp`)
Running `openlauncher mcp` starts a Model Context Protocol server (stdio for local IDE agents like Antigravity/Claude Code/Cursor, or SSE for remote CI agents) exposing structured tools:

| MCP Tool | Purpose |
| :--- | :--- |
| `inspect_workspace` | Scans build output directory and returns structured engine, target, and dependency diagnostics. |
| `generate_manifest` | Validates or updates `openlauncher.toml` with recommended runtime profiles and ignore rules. |
| `pack_release` | Executes deterministic chunking, optional encryption, and Ed25519 manifest signing. |
| `publish_and_verify` | Submits release to `index-api`, serves blobs to `scanner-worker`, and streams quarantine status until `published`. |
| `get_release_telemetry` | Reports active swarm seeder count, Web-Seed status, and download health for a release. |

### 6.3 Supply-Chain Key Hierarchy
Publishers register a root Ed25519 identity key and optional short-lived delegate keys (for CI runners or AI agents) on `index-api`. Clients verify **both** `publisher_signature` and `scanner_attestation_signature` before extracting or executing any build.

---

## 7. Automated Malware Scanning & Quarantine Pipeline

OpenLauncher automates security checks without forcing developers to upload multi-gigabyte builds through a central HTTP proxy.

```mermaid
stateDiagram-v2
    [*] --> Staged : "CLI/MCP submits signed ReleaseManifest"
    Staged --> Scanning : "scanner-worker dials publisher EndpointId via iroh-blobs"
    Scanning --> Published : "All checks pass -> signed ScanAttestation"
    Scanning --> Quarantined : "Heuristic flag / unknown packer -> manual review"
    Scanning --> Rejected : "Malware signature / path traversal / tampering"
    Quarantined --> Published : "Reviewer override + attestation"
    Quarantined --> Rejected : "Confirmed malicious"
```

### 7.1 Isolated Zero-Proxy Scanning (`services/scanner-worker`)
1. When a release enters `Staged`, `index-api` dispatches a job to an ephemeral, network-segmented `scanner-worker` container (which holds **no** database write credentials or user PII).
2. `scanner-worker` connects directly to the publisher's `iroh` `EndpointId` (or staging R2 bucket) using a one-time scan lease, verifies every chunk hash, and writes to an isolated scratch disk.
3. **Four-Stage Inspection Pipeline:**
   - **Path & Container Safety:** Rejects `..` path traversal, absolute paths, symlink escapes outside the install root, Windows reserved device names (`CON`, `PRN`, `NUL`), and hidden executables outside declared targets.
   - **Signature AV (`ClamAV`):** Streams every extracted file through `clamd`.
   - **Static & Behavioral Heuristics (`YARA` + `goblin`):** Inspects PE/ELF/Mach-O headers for anomalous RWX sections, kernel driver (`.sys`) drops, obfuscated PowerShell/VBS wrappers, and known infostealer patterns (browser/Discord/Steam credential-path access).
   - **Privacy-Preserving Hash Intelligence:** Queries SHA-256 hashes (never raw binaries, protecting unreleased indie IP) against threat-intel feeds (MalwareBazaar / VirusTotal hash lookup).
4. On pass, `scanner-worker` signs a `ScanAttestation` (`release_id`, `manifest_hash`, `scanner_version`, `verdict`, `timestamp`) with the worker enclave's Ed25519 key and submits it to `index-api`.

### 7.2 OS Trust Friction (SmartScreen & Gatekeeper)
Unsigned indie executables trigger Windows SmartScreen and macOS Gatekeeper warnings. OpenLauncher mitigates this by:
- Stripping OS download-quarantine metadata only after verifying valid `publisher_signature` + `ScanAttestation` inside the launcher's trusted runtime.
- Displaying verified publisher identity badges in the UI and providing optional CI hooks for studios that supply their own Apple Notarization or Windows Authenticode certificates.

---

## 8. Built-in P2P Multiplayer, Lobbies & Decentralized Relay Network

OpenLauncher reuses the exact same `iroh::Endpoint` running in the local daemon to deliver Steamworks-style lobbies and NAT-penetrating multiplayer with zero port-forwarding.

### 8.1 Unified `iroh` ALPN Multiplexing
Each daemon's `iroh` `Router` registers three ALPN protocols on one QUIC endpoint:
- `/iroh-blobs/1` — Game asset, patch, and shared runtime chunk transfers.
- `/iroh-gossip/1` — Swarm peer exchange and real-time multiplayer lobby state.
- `/openlauncher/mp/1` — Game networking (unreliable QUIC `DATAGRAM` frames for real-time position/input state + reliable bidirectional QUIC streams for RPCs/chat/world state).

### 8.2 License-Verified Lobbies (`LobbyTicket`)
1. **Discovery:** Host creates a lobby via `POST /v1/lobbies` on `index-api` (stored in Redis with heartbeat TTL for matchmaking filters, visibility `public | friends | invite_code`).
2. **Admission Ticket:** Any player joining a lobby requests a short-lived Ed25519-signed `LobbyTicket` (`user_id`, `game_id`, `lobby_id`, `peer_endpoint_id`, `exp`) from `index-api`. For paid games, `index-api` only issues a `LobbyTicket` if the player holds an active entitlement.
3. **P2P Lobby Mesh:** Peers join `iroh-gossip` topic `blake3("lobby:" || lobby_id)`, exchange `LobbyTicket`s during the `/openlauncher/mp/1` handshake, synchronize ready-states/team metadata, and support deterministic host migration (lowest `user_id` or explicit host handoff).

### 8.3 Dual Game Integration Modes
1. **Mode A — Zero-Code Virtual LAN Proxy (`virtual-lan`):**
   - For games that already speak LAN UDP (e.g., Godot `ENetMultiplayerPeer`, Unity Netcode, Unreal Listen Server) without integrating any SDK.
   - `crates/p2p` opens local loopback UDP sockets mapped to configured `virtual_ports` and tunnels UDP datagrams directly over `/openlauncher/mp/1` QUIC datagrams to remote peers, injecting deterministic virtual peer addresses (`127.0.x.y`) or local broadcast packets so LAN discovery works globally over the internet.
2. **Mode B — Native Local IPC SDK (`sdk`):**
   - For games built with or ported to OpenLauncher's native API.
   - The game connects to `$XDG_RUNTIME_DIR/openlauncher.sock` (Linux/macOS) or `\\.\pipe\openlauncher-ipc` (Windows) using length-prefixed JSON-RPC/MessagePack for lobby/identity events plus a dedicated local UDP/pipe datagram bridge for low-latency packets.
   - Thin, zero-dependency wrappers target Rust, C ABI (`openlauncher.h`), GDScript, C#, and TypeScript.

### 8.4 Decentralized / Community Relay Mesh (`services/relay`)
When two players sit behind strict symmetric NATs or CGNAT where UDP hole-punching fails, `iroh` falls back transparently to an `iroh-relay` node (encrypted end-to-end; the relay only sees ciphertext).
- **Admission Control:** To prevent open-relay bandwidth abuse, `openlauncher-relay` validates a lightweight `RelayAdmissionTicket` signed by `index-api` before relaying traffic.
- **Federated Operations:** Platform-hosted relays sit in major regions; studios and community operators can spin up `services/relay` containers that register latency/capacity heartbeats via `POST /v1/relays/heartbeat`, letting clients pick the lowest-RTT relay automatically.

---

## 9. Central Index Server (`services/index-api`) Surface & Data Schema

### 9.1 HTTP API Surface
| Endpoint Group | Purpose |
| :--- | :--- |
| `POST /v1/auth/login`, `/v1/auth/passkey/*`, `/v1/auth/cli-token` | User OAuth2/Passkey authentication and scoped developer/CI tokens. |
| `POST /v1/publishers/keys`, `GET /v1/publishers/{id}` | Register and rotate Ed25519 publisher signing keys. |
| `GET /v1/games`, `GET /v1/games/{slug}`, `POST /v1/games` | Catalog search, store page metadata, and game depot creation. |
| `POST /v1/releases`, `GET /v1/releases/{id}`, `POST /v1/releases/{id}/attestation` | Submit signed `ReleaseManifest`, query latest channel build, record `ScanAttestation`. |
| `POST /v1/swarm/announce` | Announce peer `EndpointId` for a `release_id` and receive up to 50 active peer hints (Redis TTL 90s). |
| `POST /v1/entitlements/{game_id}/lease`, `POST /v1/webhooks/payments` | Payment webhook ingestion (Stripe/LemonSqueezy) and X25519-sealed `EntitlementLease` issuance. |
| `POST /v1/lobbies`, `GET /v1/lobbies`, `POST /v1/lobbies/{id}/ticket` | Ephemeral matchmaking directory and Ed25519-signed `LobbyTicket` minting. |
| `POST /v1/relays/heartbeat`, `GET /v1/relays` | Federated relay registration and latency-ordered client relay discovery. |

### 9.2 Core PostgreSQL Schema
```mermaid
erDiagram
    USERS ||--o{ ENTITLEMENTS : owns
    USERS ||--o{ PUBLISHERS : administers
    PUBLISHERS ||--o{ PUBLISHER_KEYS : registers
    PUBLISHERS ||--o{ GAMES : publishes
    GAMES ||--o{ RELEASES : has
    GAMES ||--o{ ENTITLEMENTS : grants
    RELEASES ||--o| SCAN_ATTESTATIONS : verified_by

    USERS {
        uuid id PK
        text handle UK
        text email UK
        timestamptz created_at
    }
    PUBLISHERS {
        uuid id PK
        uuid owner_user_id FK
        text slug UK
        text display_name
    }
    PUBLISHER_KEYS {
        uuid id PK
        uuid publisher_id FK
        bytea ed25519_pubkey
        boolean revoked
        timestamptz created_at
    }
    GAMES {
        uuid id PK
        uuid publisher_id FK
        text slug UK
        text title
        integer price_cents
        bytea wrapped_depot_key
    }
    RELEASES {
        uuid id PK
        uuid game_id FK
        text version
        text channel
        text status
        text hash_seq_root
        jsonb manifest_json
        bytea publisher_signature
        timestamptz created_at
    }
    SCAN_ATTESTATIONS {
        uuid release_id PK, FK
        text verdict
        text scanner_version
        jsonb report_summary
        bytea scanner_signature
        timestamptz scanned_at
    }
    ENTITLEMENTS {
        uuid id PK
        uuid user_id FK
        uuid game_id FK
        text status
        text payment_ref
        timestamptz granted_at
    }
    RELAY_NODES {
        uuid id PK
        text region
        text url UK
        integer active_conns
        timestamptz last_heartbeat
    }
```

### 9.3 Ephemeral Redis / Valkey Structures
- `swarm:peers:{release_id}` — Sorted Set (`ZSET`) of `endpoint_id -> last_seen_unix` pruned at 90 seconds for instant peer bootstrap.
- `lobbies:public:{game_id}` — Hash / JSON entries with 60-second heartbeat TTL for active multiplayer rooms.
- `relays:healthy` — Sorted Set of healthy relay URLs and region tags refreshed every 15 seconds.
