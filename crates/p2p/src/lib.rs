use anyhow::{Context, Result, bail};
use bytes::Bytes;
use futures_util::StreamExt;
use iroh::address_lookup::memory::MemoryLookup;
use iroh::endpoint::presets;
use iroh::protocol::Router;
use iroh::{Endpoint, EndpointAddr, EndpointId};
use iroh_blobs::api::downloader::Downloader;
use iroh_blobs::hashseq::HashSeq;
use iroh_blobs::store::fs::FsStore;
use iroh_blobs::{BlobsProtocol, Hash, HashAndFormat};
use iroh_gossip::{Event as GossipEvent, Gossip, TopicId};
use openlauncher_protocol::ReleaseManifest;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tracing::{debug, warn};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum P2pMode {
    LocalMinimal,
    PublicN0,
}

#[derive(Debug, Clone, Default)]
pub struct TransferProgress {
    pub completed_chunks: usize,
    pub total_chunks: usize,
    pub reused_chunks: usize,
    pub p2p_chunks: usize,
    pub webseed_chunks: usize,
    pub bytes_downloaded: u64,
    pub bytes_total: u64,
    pub active_peers: usize,
}

#[derive(Debug, Clone, Default)]
pub struct TransferSummary {
    pub reused_chunks: usize,
    pub p2p_chunks: usize,
    pub webseed_chunks: usize,
    pub bytes_downloaded: u64,
}

#[derive(Clone)]
pub struct P2pNode {
    endpoint: Endpoint,
    memory_lookup: MemoryLookup,
    store: FsStore,
    gossip: Gossip,
    router: Arc<Router>,
    http: reqwest::Client,
    gossip_topics: Arc<Mutex<HashSet<String>>>,
}

impl P2pNode {
    pub async fn start(data_dir: &Path, mode: P2pMode) -> Result<Self> {
        let _ = rustls::crypto::ring::default_provider().install_default();

        std::fs::create_dir_all(data_dir)
            .with_context(|| format!("failed to create p2p data dir {}", data_dir.display()))?;

        let memory_lookup = MemoryLookup::new();
        let endpoint = match mode {
            P2pMode::LocalMinimal => {
                Endpoint::builder(presets::Minimal)
                    .address_lookup(memory_lookup.clone())
                    .bind()
                    .await
                    .context("failed to bind local minimal iroh endpoint")?
            }
            P2pMode::PublicN0 => {
                let ep = Endpoint::builder(presets::N0)
                    .address_lookup(memory_lookup.clone())
                    .bind()
                    .await
                    .context("failed to bind public n0 iroh endpoint")?;
                let _ = tokio::time::timeout(Duration::from_secs(4), ep.online()).await;
                ep
            }
        };

        let blobs_dir = data_dir.join("blobs");
        let store = FsStore::load(&blobs_dir)
            .await
            .with_context(|| format!("failed to load FsStore at {}", blobs_dir.display()))?;

        let blobs = BlobsProtocol::new(&store, None);
        let gossip = Gossip::builder().spawn(endpoint.clone());

        let router = Router::builder(endpoint.clone())
            .accept(iroh_blobs::ALPN, blobs)
            .accept(iroh_gossip::ALPN, gossip.clone())
            .spawn();

        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()?;

        Ok(Self {
            endpoint,
            memory_lookup,
            store,
            gossip,
            router: Arc::new(router),
            http,
            gossip_topics: Arc::new(Mutex::new(HashSet::new())),
        })
    }

    pub fn endpoint_id(&self) -> EndpointId {
        self.endpoint.id()
    }

    pub fn endpoint_addr(&self) -> EndpointAddr {
        self.endpoint.addr()
    }

    pub fn endpoint_addr_json(&self) -> Result<String> {
        serde_json::to_string(&self.endpoint.addr()).context("failed to serialize EndpointAddr")
    }

    pub fn register_peer_addrs(&self, addr_jsons: &[String]) -> Vec<EndpointId> {
        let mut ids = Vec::new();
        for raw in addr_jsons {
            match serde_json::from_str::<EndpointAddr>(raw) {
                Ok(addr) => {
                    let id = addr.id;
                    if id != self.endpoint.id() {
                        self.memory_lookup.add_endpoint_info(addr);
                        ids.push(id);
                    }
                }
                Err(err) => warn!("ignoring invalid EndpointAddr json: {err}"),
            }
        }
        ids
    }

    pub async fn has_chunk(&self, blake3_hex: &str) -> Result<bool> {
        let hash = parse_hash(blake3_hex)?;
        let has = self.store.blobs().has(hash).await?;
        Ok(has)
    }

    pub async fn get_chunk_bytes(&self, blake3_hex: &str) -> Result<Bytes> {
        let hash = parse_hash(blake3_hex)?;
        let bytes = self
            .store
            .blobs()
            .get_bytes(hash)
            .await
            .with_context(|| format!("failed to read blob `{blake3_hex}` from FsStore"))?;
        Ok(bytes)
    }

    pub async fn import_release_chunks(
        &self,
        release_id: &str,
        unique_hashes: &[String],
        chunk_data: &HashMap<String, Bytes>,
    ) -> Result<String> {
        let mut seq_hashes = Vec::with_capacity(unique_hashes.len());
        for expected_hex in unique_hashes {
            let bytes = chunk_data
                .get(expected_hex)
                .with_context(|| format!("missing chunk `{expected_hex}` in pack output"))?;
            let tag = self.store.blobs().add_slice(bytes.as_ref()).await?;
            let actual_hex = tag.hash.to_hex().to_string();
            if &actual_hex != expected_hex {
                bail!(
                    "iroh-blobs hash mismatch for chunk: expected {expected_hex}, got {actual_hex}"
                );
            }
            seq_hashes.push(tag.hash);
        }

        let hash_seq: HashSeq = seq_hashes.into_iter().collect();
        let seq_bytes: Bytes = hash_seq.into();
        let seq_tag = self.store.blobs().add_slice(seq_bytes.as_ref()).await?;
        let tag_name = format!("release:{release_id}");
        self.store
            .tags()
            .set(tag_name, HashAndFormat::hash_seq(seq_tag.hash))
            .await?;

        Ok(seq_tag.hash.to_hex().to_string())
    }

    pub async fn announce_on_gossip(&self, release_id: &str, bootstrap_peers: Vec<EndpointId>) {
        {
            let mut guard = self.gossip_topics.lock().unwrap();
            if !guard.insert(release_id.to_string()) {
                return;
            }
        }

        let topic_bytes = *blake3::hash(format!("openlauncher:swarm:{release_id}").as_bytes()).as_bytes();
        let topic_id = TopicId::from_bytes(topic_bytes);
        let addr_json = match self.endpoint_addr_json() {
            Ok(j) => j,
            Err(_) => return,
        };

        let Ok(topic) = self.gossip.subscribe(topic_id, bootstrap_peers).await else {
            return;
        };
        let (sender, mut receiver) = topic.split();
        let _ = sender.broadcast(addr_json.into_bytes().into()).await;

        let lookup = self.memory_lookup.clone();
        let self_id = self.endpoint.id();
        tokio::spawn(async move {
            while let Some(evt) = receiver.next().await {
                if let Ok(GossipEvent::Received(msg)) = evt
                    && let Ok(addr) = serde_json::from_slice::<EndpointAddr>(&msg.content)
                    && addr.id != self_id
                {
                    lookup.add_endpoint_info(addr);
                }
            }
        });
    }

    pub async fn ensure_release_chunks(
        &self,
        manifest: &ReleaseManifest,
        peer_addr_jsons: &[String],
        webseed_bases: &[String],
        mut on_progress: impl FnMut(TransferProgress) + Send,
    ) -> Result<TransferSummary> {
        manifest.validate()?;
        let peer_ids = self.register_peer_addrs(peer_addr_jsons);

        // Deduplicate chunks and preserve their byte sizes.
        let mut unique_chunks: Vec<(String, u64)> = Vec::new();
        let mut seen = HashSet::new();
        for file in &manifest.unsigned.files {
            for chunk in &file.chunks {
                if seen.insert(chunk.blake3.clone()) {
                    unique_chunks.push((chunk.blake3.clone(), chunk.size));
                }
            }
        }

        let total_chunks = unique_chunks.len();
        let bytes_total: u64 = unique_chunks.iter().map(|(_, s)| *s).sum();

        let mut progress = TransferProgress {
            total_chunks,
            bytes_total,
            active_peers: peer_ids.len(),
            ..Default::default()
        };

        let mut missing: Vec<(String, u64)> = Vec::new();
        for (hash_hex, size) in unique_chunks {
            if self.has_chunk(&hash_hex).await? {
                progress.reused_chunks += 1;
                progress.completed_chunks += 1;
            } else {
                missing.push((hash_hex, size));
            }
        }
        on_progress(progress.clone());

        if !missing.is_empty() && !peer_ids.is_empty() {
            self.announce_on_gossip(&manifest.unsigned.release_id, peer_ids.clone())
                .await;
        }

        let downloader = Downloader::new(&self.store, &self.endpoint);

        for (hash_hex, size) in missing {
            let hash = parse_hash(&hash_hex)?;
            let mut fetched = false;

            if !peer_ids.is_empty() {
                debug!("attempting P2P download for chunk {hash_hex} from {} peer(s)", peer_ids.len());
                match downloader
                    .download(HashAndFormat::raw(hash), peer_ids.clone())
                    .await
                {
                    Ok(_) => {
                        if self.has_chunk(&hash_hex).await? {
                            progress.p2p_chunks += 1;
                            progress.completed_chunks += 1;
                            progress.bytes_downloaded += size;
                            fetched = true;
                        }
                    }
                    Err(err) => {
                        warn!("P2P download failed for chunk {hash_hex}: {err}");
                    }
                }
            }

            if !fetched {
                for base in webseed_bases {
                    let url = format!("{}/chunks/{hash_hex}", base.trim_end_matches('/'));
                    match self.http.get(&url).send().await {
                        Ok(resp) if resp.status().is_success() => {
                            let bytes = resp.bytes().await?;
                            let actual = blake3::hash(&bytes).to_hex().to_string();
                            if actual != hash_hex {
                                warn!("webseed `{url}` returned corrupt chunk hash {actual}");
                                continue;
                            }
                            let _ = self.store.blobs().add_slice(bytes.as_ref()).await?;
                            progress.webseed_chunks += 1;
                            progress.completed_chunks += 1;
                            progress.bytes_downloaded += size;
                            fetched = true;
                            break;
                        }
                        Ok(resp) => {
                            warn!("webseed `{url}` returned HTTP {}", resp.status());
                        }
                        Err(err) => {
                            warn!("webseed `{url}` request error: {err}");
                        }
                    }
                }
            }

            if !fetched {
                bail!(
                    "failed to fetch chunk `{hash_hex}` (tried {} P2P peer(s) and {} webseed(s))",
                    peer_ids.len(),
                    webseed_bases.len()
                );
            }

            on_progress(progress.clone());
        }

        // Pin downloaded chunks as a HashSeq tag so this peer can continue seeding reliably.
        let all_hashes: Vec<Hash> = manifest
            .unique_chunk_hashes()
            .into_iter()
            .map(|h| parse_hash(&h))
            .collect::<Result<Vec<_>>>()?;
        let hash_seq: HashSeq = all_hashes.into_iter().collect();
        let seq_bytes: Bytes = hash_seq.into();
        let seq_tag = self.store.blobs().add_slice(seq_bytes.as_ref()).await?;
        let tag_name = format!("release:{}", manifest.unsigned.release_id);
        self.store
            .tags()
            .set(tag_name, HashAndFormat::hash_seq(seq_tag.hash))
            .await?;

        Ok(TransferSummary {
            reused_chunks: progress.reused_chunks,
            p2p_chunks: progress.p2p_chunks,
            webseed_chunks: progress.webseed_chunks,
            bytes_downloaded: progress.bytes_downloaded,
        })
    }

    pub async fn shutdown(self) -> Result<()> {
        let router = Arc::try_unwrap(self.router)
            .map_err(|_| anyhow::anyhow!("cannot shutdown P2pNode while clones exist"))?;
        router.shutdown().await?;
        Ok(())
    }
}

fn parse_hash(hex_str: &str) -> Result<Hash> {
    hex_str
        .parse::<Hash>()
        .with_context(|| format!("invalid BLAKE3 hash `{hex_str}`"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use openlauncher_protocol::{
        ChunkRef, ManifestFile, PublisherKeypair, RuntimeProfile, TargetConfig,
        UnsignedReleaseManifest,
    };
    use std::collections::BTreeMap;

    #[tokio::test]
    async fn p2p_transfers_multi_chunk_release_between_local_nodes() {
        let seeder_dir = tempfile::tempdir().unwrap();
        let leecher_dir = tempfile::tempdir().unwrap();

        let seeder = P2pNode::start(seeder_dir.path(), P2pMode::LocalMinimal)
            .await
            .unwrap();
        let leecher = P2pNode::start(leecher_dir.path(), P2pMode::LocalMinimal)
            .await
            .unwrap();

        let chunk_a = Bytes::from(vec![0x11u8; 300_000]);
        let chunk_b = Bytes::from(vec![0x22u8; 300_000]);
        let hash_a = blake3::hash(&chunk_a).to_hex().to_string();
        let hash_b = blake3::hash(&chunk_b).to_hex().to_string();

        let mut combined = Vec::new();
        combined.extend_from_slice(&chunk_a);
        combined.extend_from_slice(&chunk_b);
        let file_hash = blake3::hash(&combined).to_hex().to_string();

        let mut chunk_map = HashMap::new();
        chunk_map.insert(hash_a.clone(), chunk_a.clone());
        chunk_map.insert(hash_b.clone(), chunk_b.clone());

        let hash_seq_root = seeder
            .import_release_chunks("rel-p2p-test", &[hash_a.clone(), hash_b.clone()], &chunk_map)
            .await
            .unwrap();

        let kp = PublisherKeypair::generate();
        let manifest = kp
            .sign_manifest(UnsignedReleaseManifest {
                schema_version: 1,
                release_id: "rel-p2p-test".into(),
                game_id: "studio/p2p-test".into(),
                version: "0.1.0".into(),
                channel: "stable".into(),
                created_at: Utc::now(),
                total_size: combined.len() as u64,
                unique_chunk_count: 2,
                runtime_profile: RuntimeProfile::Native,
                targets: BTreeMap::from([(
                    "windows-x86_64".into(),
                    TargetConfig {
                        entrypoint: "data.bin".into(),
                        args: vec![],
                        executable: Some(false),
                    },
                )]),
                files: vec![ManifestFile {
                    path: "data.bin".into(),
                    size: combined.len() as u64,
                    executable: false,
                    plaintext_blake3: file_hash,
                    chunks: vec![
                        ChunkRef {
                            blake3: hash_a.clone(),
                            offset: 0,
                            size: chunk_a.len() as u64,
                        },
                        ChunkRef {
                            blake3: hash_b.clone(),
                            offset: chunk_a.len() as u64,
                            size: chunk_b.len() as u64,
                        },
                    ],
                }],
                hash_seq_root,
                publisher_pubkey_hex: String::new(),
            })
            .unwrap();

        let seeder_addr_json = seeder.endpoint_addr_json().unwrap();
        let summary = leecher
            .ensure_release_chunks(&manifest, &[seeder_addr_json], &[], |_| {})
            .await
            .unwrap();

        assert_eq!(summary.p2p_chunks, 2);
        assert_eq!(summary.webseed_chunks, 0);
        assert_eq!(leecher.get_chunk_bytes(&hash_a).await.unwrap(), chunk_a);
        assert_eq!(leecher.get_chunk_bytes(&hash_b).await.unwrap(), chunk_b);

        leecher.shutdown().await.unwrap();
        seeder.shutdown().await.unwrap();
    }
}
