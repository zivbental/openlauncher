use crate::config::{RuntimeProfile, TargetConfig, parse_game_id, validate_safe_rel_path};
use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChunkRef {
    pub blake3: String,
    pub offset: u64,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ManifestFile {
    pub path: String,
    pub size: u64,
    pub executable: bool,
    pub plaintext_blake3: String,
    pub chunks: Vec<ChunkRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnsignedReleaseManifest {
    pub schema_version: u32,
    pub release_id: String,
    pub game_id: String,
    pub version: String,
    pub channel: String,
    pub created_at: DateTime<Utc>,
    pub total_size: u64,
    pub unique_chunk_count: usize,
    pub runtime_profile: RuntimeProfile,
    pub targets: BTreeMap<String, TargetConfig>,
    pub files: Vec<ManifestFile>,
    pub hash_seq_root: String,
    pub publisher_pubkey_hex: String,
}

impl UnsignedReleaseManifest {
    pub fn canonical_bytes(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self).context("failed to serialize canonical unsigned manifest")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReleaseManifest {
    #[serde(flatten)]
    pub unsigned: UnsignedReleaseManifest,
    pub publisher_signature_hex: String,
}

impl ReleaseManifest {
    pub fn verify_signature(&self) -> Result<()> {
        let pub_bytes = hex::decode(&self.unsigned.publisher_pubkey_hex)
            .context("invalid publisher_pubkey_hex")?;
        let pub_arr: [u8; 32] = pub_bytes
            .try_into()
            .map_err(|_| anyhow::anyhow!("publisher public key must be 32 bytes"))?;
        let verifying_key = VerifyingKey::from_bytes(&pub_arr)
            .context("invalid Ed25519 publisher public key")?;

        let sig_bytes = hex::decode(&self.publisher_signature_hex)
            .context("invalid publisher_signature_hex")?;
        let sig_arr: [u8; 64] = sig_bytes
            .try_into()
            .map_err(|_| anyhow::anyhow!("Ed25519 signature must be 64 bytes"))?;
        let signature = Signature::from_bytes(&sig_arr);

        let canonical = self.unsigned.canonical_bytes()?;
        verifying_key
            .verify(&canonical, &signature)
            .context("release manifest signature verification failed")?;
        Ok(())
    }

    pub fn validate(&self) -> Result<()> {
        if self.unsigned.schema_version != 1 {
            bail!("unsupported manifest schema_version {}", self.unsigned.schema_version);
        }
        parse_game_id(&self.unsigned.game_id)?;
        for (target, cfg) in &self.unsigned.targets {
            validate_safe_rel_path(&cfg.entrypoint)
                .with_context(|| format!("unsafe target entrypoint for {target}"))?;
        }
        for file in &self.unsigned.files {
            validate_safe_rel_path(&file.path)
                .with_context(|| format!("unsafe file path `{}`", file.path))?;
        }
        self.verify_signature()?;
        Ok(())
    }

    pub fn unique_chunk_hashes(&self) -> Vec<String> {
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for file in &self.unsigned.files {
            for chunk in &file.chunks {
                if seen.insert(chunk.blake3.clone()) {
                    out.push(chunk.blake3.clone());
                }
            }
        }
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct KeyfileDisk {
    pubkey_hex: String,
    secret_hex: String,
}

#[derive(Clone)]
pub struct PublisherKeypair {
    signing_key: SigningKey,
}

impl PublisherKeypair {
    pub fn generate() -> Self {
        let signing_key = SigningKey::generate(&mut OsRng);
        Self { signing_key }
    }

    pub fn from_secret_hex(secret_hex: &str) -> Result<Self> {
        let bytes = hex::decode(secret_hex.trim()).context("invalid secret key hex")?;
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| anyhow::anyhow!("Ed25519 secret key must be 32 bytes"))?;
        Ok(Self {
            signing_key: SigningKey::from_bytes(&arr),
        })
    }

    pub fn secret_hex(&self) -> String {
        hex::encode(self.signing_key.to_bytes())
    }

    pub fn pubkey_hex(&self) -> String {
        hex::encode(self.signing_key.verifying_key().to_bytes())
    }

    pub fn save_to_path(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let disk = KeyfileDisk {
            pubkey_hex: self.pubkey_hex(),
            secret_hex: self.secret_hex(),
        };
        let json = serde_json::to_string_pretty(&disk)?;
        std::fs::write(path, json)
            .with_context(|| format!("failed to write keyfile {}", path.display()))?;
        Ok(())
    }

    pub fn load_from_path(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path)
            .with_context(|| format!("failed to read keyfile {}", path.display()))?;
        let disk: KeyfileDisk = serde_json::from_str(&raw).context("invalid keyfile JSON")?;
        let kp = Self::from_secret_hex(&disk.secret_hex)?;
        if kp.pubkey_hex() != disk.pubkey_hex {
            bail!("keyfile public key does not match secret key");
        }
        Ok(kp)
    }

    pub fn load_or_create(path: &Path) -> Result<Self> {
        if path.exists() {
            Self::load_from_path(path)
        } else {
            let kp = Self::generate();
            kp.save_to_path(path)?;
            Ok(kp)
        }
    }

    pub fn sign_manifest(&self, mut unsigned: UnsignedReleaseManifest) -> Result<ReleaseManifest> {
        unsigned.publisher_pubkey_hex = self.pubkey_hex();
        let canonical = unsigned.canonical_bytes()?;
        let sig = self.signing_key.sign(&canonical);
        Ok(ReleaseManifest {
            unsigned,
            publisher_signature_hex: hex::encode(sig.to_bytes()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_and_detect_tampering() {
        let kp = PublisherKeypair::generate();
        let unsigned = UnsignedReleaseManifest {
            schema_version: 1,
            release_id: "rel-1".into(),
            game_id: "studio/test-game".into(),
            version: "0.1.0".into(),
            channel: "stable".into(),
            created_at: Utc::now(),
            total_size: 42,
            unique_chunk_count: 1,
            runtime_profile: RuntimeProfile::Native,
            targets: BTreeMap::from([(
                "windows-x86_64".into(),
                TargetConfig {
                    entrypoint: "game.exe".into(),
                    args: vec![],
                    executable: Some(true),
                },
            )]),
            files: vec![ManifestFile {
                path: "game.exe".into(),
                size: 42,
                executable: true,
                plaintext_blake3: "00".repeat(32),
                chunks: vec![ChunkRef {
                    blake3: "00".repeat(32),
                    offset: 0,
                    size: 42,
                }],
            }],
            hash_seq_root: "11".repeat(32),
            publisher_pubkey_hex: String::new(),
        };

        let mut signed = kp.sign_manifest(unsigned).unwrap();
        signed.validate().unwrap();

        // Tampering with version must invalidate the Ed25519 signature.
        signed.unsigned.version = "0.1.1".into();
        assert!(signed.verify_signature().is_err());
    }
}
