use anyhow::{Context, Result, bail};
use openlauncher_protocol::{
    BuildSection, GameSection, OpenLauncherConfig, ReleaseManifest, RuntimeProfile,
    RuntimeSection, TargetConfig, validate_safe_rel_path,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceInspection {
    pub root: String,
    pub detected_engine: String,
    pub total_files: usize,
    pub total_bytes: u64,
    pub detected_targets: BTreeMap<String, TargetConfig>,
    pub suggested_config: OpenLauncherConfig,
    pub warnings: Vec<String>,
}

pub struct LaunchedProcess {
    pub child: tokio::process::Child,
    pub target_triple: String,
    pub entrypoint_path: PathBuf,
    pub save_dir: PathBuf,
}

pub fn current_target_triple() -> &'static str {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        "windows-x86_64"
    }
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    {
        "windows-aarch64"
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        "linux-x86_64"
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        "linux-aarch64"
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        "macos-aarch64"
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        "macos-x86_64"
    }
}

pub fn inspect_workspace(
    dir: &Path,
    game_id_override: Option<&str>,
    name_override: Option<&str>,
) -> Result<WorkspaceInspection> {
    if !dir.is_dir() {
        bail!("workspace `{}` is not a directory", dir.display());
    }
    let canonical = std::fs::canonicalize(dir)?;
    let mut total_files = 0usize;
    let mut total_bytes = 0u64;
    let mut rel_files: Vec<String> = Vec::new();
    let mut has_project_godot = false;
    let mut has_pck = false;
    let mut has_unity = false;
    let mut has_unreal = false;
    let mut has_love = false;
    let mut has_index_html = false;

    for entry in WalkDir::new(&canonical).follow_links(false) {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(&canonical)?
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        if rel.starts_with(".openlauncher") || rel.starts_with(".git") || rel == "openlauncher.toml" || rel == "openlauncher.manifest.json" {
            continue;
        }
        total_files += 1;
        total_bytes += entry.metadata()?.len();

        let lower = rel.to_ascii_lowercase();
        if lower == "project.godot" {
            has_project_godot = true;
        }
        if lower.ends_with(".pck") {
            has_pck = true;
        }
        if lower.contains("unityplayer.dll") || lower.ends_with("_data/globalgamemanagers") {
            has_unity = true;
        }
        if lower.contains("engine/binaries") || lower.ends_with(".uproject") {
            has_unreal = true;
        }
        if lower.ends_with(".love") {
            has_love = true;
        }
        if lower == "index.html" {
            has_index_html = true;
        }
        rel_files.push(rel);
    }
    rel_files.sort();

    let detected_engine = if has_unity {
        "Unity"
    } else if has_unreal {
        "Unreal"
    } else if has_project_godot {
        "Godot 4"
    } else if has_pck {
        "Godot"
    } else if has_love {
        "Love2D"
    } else if has_index_html {
        "Web/WASM"
    } else {
        "Native"
    }
    .to_string();

    let mut detected_targets = BTreeMap::new();
    let mut warnings = Vec::new();

    for rel in &rel_files {
        let lower = rel.to_ascii_lowercase();
        if (lower.ends_with(".exe") || lower.ends_with(".bat") || lower.ends_with(".cmd"))
            && !lower.contains("unitycrashhandler")
            && !detected_targets.contains_key("windows-x86_64")
        {
            detected_targets.insert(
                "windows-x86_64".to_string(),
                TargetConfig {
                    entrypoint: rel.clone(),
                    args: vec![],
                    executable: Some(true),
                },
            );
        } else if (lower.ends_with(".x86_64") || lower.ends_with(".sh") || lower.ends_with(".appimage"))
            && !detected_targets.contains_key("linux-x86_64")
        {
            detected_targets.insert(
                "linux-x86_64".to_string(),
                TargetConfig {
                    entrypoint: rel.clone(),
                    args: vec![],
                    executable: Some(true),
                },
            );
        } else if (lower.ends_with(".app") || lower.contains(".app/contents/macos/"))
            && !detected_targets.contains_key("macos-aarch64")
        {
            detected_targets.insert(
                "macos-aarch64".to_string(),
                TargetConfig {
                    entrypoint: rel.clone(),
                    args: vec![],
                    executable: Some(true),
                },
            );
        }
    }

    if detected_targets.is_empty() && has_project_godot {
        for triple in ["windows-x86_64", "linux-x86_64", "macos-aarch64"] {
            detected_targets.insert(
                triple.to_string(),
                TargetConfig {
                    entrypoint: "project.godot".to_string(),
                    args: vec![],
                    executable: Some(false),
                },
            );
        }
    }

    if detected_targets.is_empty() && has_index_html {
        detected_targets.insert(
            "web".to_string(),
            TargetConfig {
                entrypoint: "index.html".to_string(),
                args: vec![],
                executable: Some(false),
            },
        );
    }

    if detected_targets.is_empty() {
        warnings.push("No obvious platform executable detected; please set [targets.<platform>].entrypoint manually.".to_string());
        if let Some(first) = rel_files.first() {
            detected_targets.insert(
                current_target_triple().to_string(),
                TargetConfig {
                    entrypoint: first.clone(),
                    args: vec![],
                    executable: Some(false),
                },
            );
        }
    }

    let folder_name = canonical
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("my-game");
    let godot_name = if has_project_godot {
        parse_godot_project_name(&canonical.join("project.godot"))
    } else {
        None
    };
    let slug = sanitize_slug(folder_name);
    let game_id = game_id_override
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("indie-dev/{slug}"));
    let game_name = name_override
        .map(|s| s.to_string())
        .or(godot_name)
        .unwrap_or_else(|| folder_name.to_string());

    let profile = if has_index_html && detected_targets.contains_key("web") && detected_targets.len() == 1 {
        RuntimeProfile::Web
    } else if has_project_godot && detected_targets.values().all(|t| t.entrypoint == "project.godot") {
        RuntimeProfile::EngineRuntime
    } else {
        RuntimeProfile::Native
    };

    let suggested_config = OpenLauncherConfig {
        game: GameSection {
            id: game_id,
            name: game_name,
            version: "0.1.0".to_string(),
            channel: "stable".to_string(),
            description: Some(format!("Built with {detected_engine}")),
        },
        build: BuildSection::default(),
        runtime: RuntimeSection {
            profile,
            allow_compat_fallback: false,
        },
        targets: detected_targets.clone(),
        multiplayer: None,
    };

    Ok(WorkspaceInspection {
        root: canonical.display().to_string(),
        detected_engine,
        total_files,
        total_bytes,
        detected_targets,
        suggested_config,
        warnings,
    })
}

pub async fn launch_installed_game(
    manifest: &ReleaseManifest,
    install_dir: &Path,
    data_root: &Path,
) -> Result<LaunchedProcess> {
    manifest.validate()?;
    let target_triple = current_target_triple();
    let target = manifest
        .unsigned
        .targets
        .get(target_triple)
        .with_context(|| {
            let available: Vec<_> = manifest.unsigned.targets.keys().cloned().collect();
            format!(
                "release `{}` has no target for `{target_triple}` (available: {})",
                manifest.unsigned.game_id,
                available.join(", ")
            )
        })?;

    validate_safe_rel_path(&target.entrypoint)?;
    let canonical_install = strip_windows_unc_prefix(&std::fs::canonicalize(install_dir)
        .with_context(|| format!("missing install dir {}", install_dir.display()))?);
    let entry_path = canonical_install.join(&target.entrypoint);
    let canonical_entry = strip_windows_unc_prefix(&std::fs::canonicalize(&entry_path).with_context(|| {
        format!(
            "entrypoint `{}` missing at {}",
            target.entrypoint,
            entry_path.display()
        )
    })?);
    if !canonical_entry.starts_with(&canonical_install) {
        bail!("entrypoint `{}` escapes install directory", target.entrypoint);
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&canonical_entry)?.permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&canonical_entry, perms)?;
    }

    let safe_game_dir = manifest.unsigned.game_id.replace('/', "__");
    let save_dir = data_root.join("saves").join(safe_game_dir);
    std::fs::create_dir_all(&save_dir)?;

    let mut cmd = if manifest.unsigned.runtime_profile == RuntimeProfile::EngineRuntime
        && (target.entrypoint == "project.godot" || target.entrypoint.ends_with(".pck"))
    {
        let godot_bin = resolve_godot_runtime(data_root)?;
        if target.entrypoint == "project.godot" {
            if !canonical_install.join(".godot").join("imported").exists() {
                let console_bin = resolve_godot_console(&godot_bin);
                let _ = tokio::process::Command::new(&console_bin)
                    .arg("--headless")
                    .arg("--path")
                    .arg(&canonical_install)
                    .arg("--import")
                    .current_dir(&canonical_install)
                    .status()
                    .await;
            }
            let mut c = tokio::process::Command::new(&godot_bin);
            c.arg("--path")
                .arg(&canonical_install)
                .args(&target.args)
                .current_dir(&canonical_install);
            c
        } else {
            let mut c = tokio::process::Command::new(&godot_bin);
            c.arg("--main-pack")
                .arg(&canonical_entry)
                .args(&target.args)
                .current_dir(canonical_entry.parent().unwrap_or(&canonical_install));
            c
        }
    } else {
        let mut c = build_os_command(&canonical_entry, &target.args);
        c.current_dir(canonical_entry.parent().unwrap_or(&canonical_install));
        c
    };

    cmd.env("OPENLAUNCHER_GAME_ID", &manifest.unsigned.game_id)
        .env("OPENLAUNCHER_RELEASE_ID", &manifest.unsigned.release_id)
        .env("OPENLAUNCHER_VERSION", &manifest.unsigned.version)
        .env("OPENLAUNCHER_SAVE_DIR", &save_dir);

    let child = cmd.spawn().with_context(|| {
        format!("failed to spawn entrypoint {}", canonical_entry.display())
    })?;

    Ok(LaunchedProcess {
        child,
        target_triple: target_triple.to_string(),
        entrypoint_path: canonical_entry,
        save_dir,
    })
}

fn build_os_command(entry: &Path, args: &[String]) -> tokio::process::Command {
    #[cfg(target_os = "windows")]
    {
        let is_batch = entry
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| matches!(e.to_ascii_lowercase().as_str(), "bat" | "cmd"))
            .unwrap_or(false);
        if is_batch {
            let mut cmd = tokio::process::Command::new("cmd");
            cmd.arg("/C").arg(entry).args(args);
            return cmd;
        }
    }
    let mut cmd = tokio::process::Command::new(entry);
    cmd.args(args);
    cmd
}

fn parse_godot_project_name(project_godot: &Path) -> Option<String> {
    let raw = std::fs::read_to_string(project_godot).ok()?;
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("config/name=") {
            let unquoted = rest.trim().trim_matches('"');
            if !unquoted.is_empty() {
                return Some(unquoted.to_string());
            }
        }
    }
    None
}

fn resolve_godot_runtime(data_root: &Path) -> Result<PathBuf> {
    if let Some(env_bin) = std::env::var_os("OPENLAUNCHER_GODOT_BIN") {
        let p = PathBuf::from(env_bin);
        if p.exists() {
            return Ok(p);
        }
    }

    let bin_name = if cfg!(windows) { "godot.exe" } else { "godot" };
    let managed = data_root
        .join("runtimes")
        .join("godot-4.7.2")
        .join(bin_name);
    if managed.exists() {
        return Ok(managed);
    }

    // Check shared default ~/.openlauncher/data/runtimes when data_root is an instance fallback dir.
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        let shared = PathBuf::from(home)
            .join(".openlauncher")
            .join("data")
            .join("runtimes")
            .join("godot-4.7.2")
            .join(bin_name);
        if shared.exists() {
            return Ok(shared);
        }
    }

    Ok(PathBuf::from(bin_name))
}

fn resolve_godot_console(godot_bin: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(parent) = godot_bin.parent() {
            let console = parent.join("godot_console.exe");
            if console.exists() {
                return console;
            }
        }
    }
    godot_bin.to_path_buf()
}

fn strip_windows_unc_prefix(path: &Path) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        let s = path.to_string_lossy();
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(stripped);
        }
    }
    path.to_path_buf()
}

fn sanitize_slug(raw: &str) -> String {
    let s: String = raw
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = s.trim_matches('-');
    if trimmed.is_empty() {
        "indie-game".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspect_detects_godot_pck_and_exe() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("MyGame.exe"), b"MZ").unwrap();
        std::fs::write(dir.path().join("MyGame.pck"), b"GDPC").unwrap();

        let report = inspect_workspace(dir.path(), None, None).unwrap();
        assert_eq!(report.detected_engine, "Godot");
        assert!(report.detected_targets.contains_key("windows-x86_64"));
    }

    #[test]
    fn inspect_detects_godot4_project_runtime() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("project.godot"),
            "[application]\nconfig/name=\"Fish Eat Fish\"\n",
        )
        .unwrap();

        let report = inspect_workspace(dir.path(), None, None).unwrap();
        assert_eq!(report.detected_engine, "Godot 4");
        assert_eq!(
            report.suggested_config.runtime.profile,
            RuntimeProfile::EngineRuntime
        );
        assert_eq!(report.suggested_config.game.name, "Fish Eat Fish");
        assert_eq!(
            report
                .suggested_config
                .targets
                .get("windows-x86_64")
                .map(|t| t.entrypoint.as_str()),
            Some("project.godot")
        );
    }
}
