use anyhow::{Context, Result, bail};
use bytes::Bytes;
use fastcdc::v2020::FastCDC;
use globset::{Glob, GlobSet, GlobSetBuilder};
use openlauncher_protocol::{ChunkRef, ManifestFile, ReleaseManifest, validate_safe_rel_path};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub const FASTCDC_MIN: usize = 262_144;
pub const FASTCDC_AVG: usize = 1_048_576;
pub const FASTCDC_MAX: usize = 4_194_304;

#[derive(Debug, Clone)]
pub struct PackOutput {
    pub files: Vec<ManifestFile>,
    pub unique_chunks: Vec<String>,
    pub chunk_data: HashMap<String, Bytes>,
    pub total_size: u64,
}

#[derive(Debug, Clone)]
pub struct DeltaPlan {
    pub missing_chunks: Vec<String>,
    pub reused_chunks: usize,
    pub total_unique_chunks: usize,
    pub bytes_to_download: u64,
    pub bytes_reused: u64,
}

pub fn pack_directory(root: &Path, extra_ignores: &[String]) -> Result<PackOutput> {
    if !root.is_dir() {
        bail!("build root `{}` is not a directory", root.display());
    }
    let canonical_root = fs::canonicalize(root)
        .with_context(|| format!("failed to canonicalize build root {}", root.display()))?;

    let ignore_set = build_ignore_set(extra_ignores)?;

    let mut entries: Vec<(String, PathBuf)> = Vec::new();
    for entry in WalkDir::new(&canonical_root).follow_links(false) {
        let entry = entry?;
        if entry.file_type().is_symlink() {
            let target = fs::canonicalize(entry.path()).with_context(|| {
                format!("broken symlink at {}", entry.path().display())
            })?;
            if !target.starts_with(&canonical_root) {
                bail!(
                    "symlink `{}` escapes build root",
                    entry.path().display()
                );
            }
            if target.is_dir() {
                continue;
            }
        } else if !entry.file_type().is_file() {
            continue;
        }

        let rel = entry
            .path()
            .strip_prefix(&canonical_root)
            .context("entry outside canonical root")?;
        let rel_str = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");

        if ignore_set.is_match(&rel_str) {
            continue;
        }
        validate_safe_rel_path(&rel_str)?;
        entries.push((rel_str, entry.path().to_path_buf()));
    }

    entries.sort_by(|a, b| a.0.cmp(&b.0));
    if entries.is_empty() {
        bail!("no packable files found in {}", root.display());
    }

    let mut files = Vec::with_capacity(entries.len());
    let mut unique_chunks = Vec::new();
    let mut seen_chunks = HashSet::new();
    let mut chunk_data: HashMap<String, Bytes> = HashMap::new();
    let mut total_size: u64 = 0;

    for (rel_path, abs_path) in entries {
        let raw = fs::read(&abs_path)
            .with_context(|| format!("failed to read file {}", abs_path.display()))?;
        let file_size = raw.len() as u64;
        total_size += file_size;

        let plaintext_blake3 = blake3::hash(&raw).to_hex().to_string();
        let executable = detect_executable(&abs_path, &raw)?;

        let mut chunks = Vec::new();
        if raw.len() < FASTCDC_MIN as usize {
            let hash = plaintext_blake3.clone();
            if seen_chunks.insert(hash.clone()) {
                unique_chunks.push(hash.clone());
                chunk_data.insert(hash.clone(), Bytes::from(raw));
            }
            chunks.push(ChunkRef {
                blake3: hash,
                offset: 0,
                size: file_size,
            });
        } else {
            let chunker = FastCDC::new(&raw, FASTCDC_MIN, FASTCDC_AVG, FASTCDC_MAX);
            for c in chunker {
                let slice = &raw[c.offset..c.offset + c.length];
                let hash = blake3::hash(slice).to_hex().to_string();
                if seen_chunks.insert(hash.clone()) {
                    unique_chunks.push(hash.clone());
                    chunk_data.insert(hash.clone(), Bytes::copy_from_slice(slice));
                }
                chunks.push(ChunkRef {
                    blake3: hash,
                    offset: c.offset as u64,
                    size: c.length as u64,
                });
            }
        }

        files.push(ManifestFile {
            path: rel_path,
            size: file_size,
            executable,
            plaintext_blake3,
            chunks,
        });
    }

    Ok(PackOutput {
        files,
        unique_chunks,
        chunk_data,
        total_size,
    })
}

pub fn compute_delta_plan(
    manifest: &ReleaseManifest,
    mut has_chunk: impl FnMut(&str) -> bool,
) -> DeltaPlan {
    let mut seen = HashSet::new();
    let mut missing_chunks = Vec::new();
    let mut reused_chunks = 0usize;
    let mut bytes_to_download = 0u64;
    let mut bytes_reused = 0u64;

    for file in &manifest.unsigned.files {
        for chunk in &file.chunks {
            if !seen.insert(chunk.blake3.clone()) {
                continue;
            }
            if has_chunk(&chunk.blake3) {
                reused_chunks += 1;
                bytes_reused += chunk.size;
            } else {
                missing_chunks.push(chunk.blake3.clone());
                bytes_to_download += chunk.size;
            }
        }
    }

    DeltaPlan {
        total_unique_chunks: seen.len(),
        missing_chunks,
        reused_chunks,
        bytes_to_download,
        bytes_reused,
    }
}

pub fn reconstruct_directory(
    manifest: &ReleaseManifest,
    install_dir: &Path,
    mut fetch_chunk: impl FnMut(&str) -> Result<Bytes>,
) -> Result<()> {
    manifest.validate()?;

    let parent = install_dir
        .parent()
        .context("install_dir must have a parent directory")?;
    fs::create_dir_all(parent)?;

    let staging_name = format!(
        ".staging-{}-{}",
        install_dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("app"),
        std::process::id()
    );
    let staging_dir = parent.join(staging_name);
    if staging_dir.exists() {
        fs::remove_dir_all(&staging_dir)?;
    }
    fs::create_dir_all(&staging_dir)?;

    let write_res: Result<()> = (|| {
        for file in &manifest.unsigned.files {
            validate_safe_rel_path(&file.path)?;
            let target_path = staging_dir.join(&file.path);
            if let Some(dir) = target_path.parent() {
                fs::create_dir_all(dir)?;
            }

            let mut out = fs::File::create(&target_path)
                .with_context(|| format!("failed to create {}", target_path.display()))?;
            let mut file_hasher = blake3::Hasher::new();
            let mut written: u64 = 0;

            for chunk_ref in &file.chunks {
                let bytes = fetch_chunk(&chunk_ref.blake3)?;
                let actual_chunk_hash = blake3::hash(&bytes).to_hex().to_string();
                if actual_chunk_hash != chunk_ref.blake3 {
                    bail!(
                        "chunk hash mismatch for `{}`: expected {}, got {}",
                        file.path,
                        chunk_ref.blake3,
                        actual_chunk_hash
                    );
                }
                if bytes.len() as u64 != chunk_ref.size {
                    bail!(
                        "chunk size mismatch for `{}`: expected {}, got {}",
                        file.path,
                        chunk_ref.size,
                        bytes.len()
                    );
                }
                out.write_all(&bytes)?;
                file_hasher.update(&bytes);
                written += bytes.len() as u64;
            }

            out.flush()?;
            if written != file.size {
                bail!(
                    "reconstructed file `{}` size mismatch: expected {}, got {}",
                    file.path,
                    file.size,
                    written
                );
            }
            let actual_file_hash = file_hasher.finalize().to_hex().to_string();
            if actual_file_hash != file.plaintext_blake3 {
                bail!(
                    "reconstructed file `{}` blake3 mismatch: expected {}, got {}",
                    file.path,
                    file.plaintext_blake3,
                    actual_file_hash
                );
            }

            #[cfg(unix)]
            if file.executable {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = fs::metadata(&target_path)?.permissions();
                perms.set_mode(0o755);
                fs::set_permissions(&target_path, perms)?;
            }
        }
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_dir_all(&staging_dir);
        return Err(err);
    }

    let backup_dir = parent.join(format!("{}.bak", staging_dir.file_name().unwrap().to_string_lossy()));
    if backup_dir.exists() {
        let _ = fs::remove_dir_all(&backup_dir);
    }
    if install_dir.exists() {
        fs::rename(install_dir, &backup_dir).with_context(|| {
            format!("failed to move old install dir {}", install_dir.display())
        })?;
    }
    if let Err(err) = fs::rename(&staging_dir, install_dir) {
        if backup_dir.exists() {
            let _ = fs::rename(&backup_dir, install_dir);
        }
        return Err(err).context("failed to move staging directory into install_dir");
    }
    if backup_dir.exists() {
        let _ = fs::remove_dir_all(&backup_dir);
    }
    Ok(())
}

fn build_ignore_set(extra_ignores: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    let defaults = [
        "**/.DS_Store",
        ".DS_Store",
        "**/Thumbs.db",
        "Thumbs.db",
        "**/*Zone.Identifier",
        ".git",
        ".git/**",
        ".godot/editor",
        ".godot/editor/**",
        ".godot/shader_cache",
        ".godot/shader_cache/**",
        ".openlauncher",
        ".openlauncher/**",
        "openlauncher.toml",
        "openlauncher.manifest.json",
    ];
    for pat in defaults.iter().map(|s| *s).chain(extra_ignores.iter().map(|s| s.as_str())) {
        builder.add(Glob::new(pat).with_context(|| format!("invalid ignore glob `{pat}`"))?);
    }
    Ok(builder.build()?)
}

fn detect_executable(path: &Path, content: &[u8]) -> Result<bool> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if fs::metadata(path)?.permissions().mode() & 0o111 != 0 {
            return Ok(true);
        }
    }

    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        let lower = ext.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "exe" | "bat" | "cmd" | "sh" | "appimage" | "command" | "run" | "x86_64"
        ) {
            return Ok(true);
        }
    }

    // ELF, Mach-O, PE MZ, or shebang scripts
    if content.starts_with(b"\x7fELF")
        || content.starts_with(b"#!")
        || content.starts_with(b"\xfe\xed\xfa\xce")
        || content.starts_with(b"\xfe\xed\xfa\xcf")
        || content.starts_with(b"\xcf\xfa\xed\xfe")
        || content.starts_with(b"\xca\xfe\xba\xbe")
    {
        return Ok(true);
    }

    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use openlauncher_protocol::{PublisherKeypair, RuntimeProfile, TargetConfig, UnsignedReleaseManifest};
    use std::collections::BTreeMap;

    #[test]
    fn fastcdc_delta_reuses_unchanged_chunks_after_midfile_patch() {
        let dir = tempfile::tempdir().unwrap();
        let pak_path = dir.path().join("assets.pak");

        // Create a deterministic 3 MiB pseudo-random buffer (FastCDC needs entropy to find cut points).
        let mut data = vec![0u8; 3 * 1024 * 1024];
        let mut state: u64 = 0x1234_5678_9abc_def0;
        for b in &mut data {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            *b = (state >> 32) as u8;
        }
        fs::write(&pak_path, &data).unwrap();

        let pack_v1 = pack_directory(dir.path(), &[]).unwrap();
        assert!(pack_v1.unique_chunks.len() >= 2, "expected multiple FastCDC chunks");

        // Patch 4 KiB near the middle of the file.
        for i in (1_500_000)..(1_504_096) {
            data[i] ^= 0xAA;
        }
        fs::write(&pak_path, &data).unwrap();
        let pack_v2 = pack_directory(dir.path(), &[]).unwrap();

        let kp = PublisherKeypair::generate();
        let manifest_v2 = kp
            .sign_manifest(UnsignedReleaseManifest {
                schema_version: 1,
                release_id: "rel-2".into(),
                game_id: "studio/delta-test".into(),
                version: "0.2.0".into(),
                channel: "stable".into(),
                created_at: Utc::now(),
                total_size: pack_v2.total_size,
                unique_chunk_count: pack_v2.unique_chunks.len(),
                runtime_profile: RuntimeProfile::Native,
                targets: BTreeMap::from([(
                    "windows-x86_64".into(),
                    TargetConfig {
                        entrypoint: "assets.pak".into(),
                        args: vec![],
                        executable: Some(false),
                    },
                )]),
                files: pack_v2.files.clone(),
                hash_seq_root: "00".repeat(32),
                publisher_pubkey_hex: String::new(),
            })
            .unwrap();

        let plan = compute_delta_plan(&manifest_v2, |h| pack_v1.chunk_data.contains_key(h));
        assert!(plan.reused_chunks >= 1, "expected at least one reused FastCDC chunk");
        assert!(plan.missing_chunks.len() < plan.total_unique_chunks);

        // Reconstruct into an install directory and verify exact byte parity.
        let mut combined = pack_v1.chunk_data;
        combined.extend(pack_v2.chunk_data);
        let install_dir = dir.path().join("installed");
        reconstruct_directory(&manifest_v2, &install_dir, |h| {
            combined
                .get(h)
                .cloned()
                .context("missing chunk in test store")
        })
        .unwrap();

        assert_eq!(fs::read(install_dir.join("assets.pak")).unwrap(), data);
    }

    #[test]
    fn corrupt_chunk_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("hello.txt"), b"hello openlauncher").unwrap();
        let pack = pack_directory(dir.path(), &[]).unwrap();
        let kp = PublisherKeypair::generate();
        let manifest = kp
            .sign_manifest(UnsignedReleaseManifest {
                schema_version: 1,
                release_id: "rel-bad".into(),
                game_id: "studio/corrupt-test".into(),
                version: "0.1.0".into(),
                channel: "stable".into(),
                created_at: Utc::now(),
                total_size: pack.total_size,
                unique_chunk_count: pack.unique_chunks.len(),
                runtime_profile: RuntimeProfile::Native,
                targets: BTreeMap::from([(
                    "windows-x86_64".into(),
                    TargetConfig {
                        entrypoint: "hello.txt".into(),
                        args: vec![],
                        executable: Some(false),
                    },
                )]),
                files: pack.files,
                hash_seq_root: "00".repeat(32),
                publisher_pubkey_hex: String::new(),
            })
            .unwrap();

        let install_dir = dir.path().join("out");
        let err = reconstruct_directory(&manifest, &install_dir, |_| {
            Ok(Bytes::from_static(b"tampered payload!!"))
        });
        assert!(err.is_err());
    }
}
