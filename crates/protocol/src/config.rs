use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum RuntimeProfile {
    Native,
    Web,
    EngineRuntime,
    CompatWin,
}

impl Default for RuntimeProfile {
    fn default() -> Self {
        Self::Native
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameSection {
    /// Canonical identifier in `<publisher>/<slug>` format.
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default = "default_channel")]
    pub channel: String,
    #[serde(default)]
    pub description: Option<String>,
}

fn default_channel() -> String {
    "stable".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BuildSection {
    #[serde(default = "default_build_root")]
    pub root: String,
    #[serde(default)]
    pub ignore: Vec<String>,
    #[serde(default = "default_encryption")]
    pub encryption: String,
}

fn default_build_root() -> String {
    ".".to_string()
}

fn default_encryption() -> String {
    "none".to_string()
}

impl Default for BuildSection {
    fn default() -> Self {
        Self {
            root: default_build_root(),
            ignore: vec![
                "**/*.pdb".to_string(),
                "**/.DS_Store".to_string(),
                "**/Thumbs.db".to_string(),
            ],
            encryption: default_encryption(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct RuntimeSection {
    #[serde(default)]
    pub profile: RuntimeProfile,
    #[serde(default)]
    pub allow_compat_fallback: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TargetConfig {
    pub entrypoint: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub executable: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MultiplayerConfig {
    #[serde(default = "default_mp_mode")]
    pub mode: String,
    #[serde(default)]
    pub virtual_ports: Vec<u16>,
    #[serde(default)]
    pub max_players: Option<u16>,
}

fn default_mp_mode() -> String {
    "none".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpenLauncherConfig {
    pub game: GameSection,
    #[serde(default)]
    pub build: BuildSection,
    #[serde(default)]
    pub runtime: RuntimeSection,
    #[serde(default)]
    pub targets: BTreeMap<String, TargetConfig>,
    #[serde(default)]
    pub multiplayer: Option<MultiplayerConfig>,
}

impl OpenLauncherConfig {
    pub fn from_toml_str(raw: &str) -> Result<Self> {
        let cfg: Self = toml::from_str(raw).context("failed to parse openlauncher.toml")?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn load(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path)
            .with_context(|| format!("failed to read config at {}", path.display()))?;
        Self::from_toml_str(&raw)
    }

    pub fn to_toml_pretty(&self) -> Result<String> {
        toml::to_string_pretty(self).context("failed to serialize openlauncher.toml")
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate()?;
        let body = self.to_toml_pretty()?;
        std::fs::write(path, body)
            .with_context(|| format!("failed to write config at {}", path.display()))
    }

    pub fn publisher_and_slug(&self) -> Result<(&str, &str)> {
        parse_game_id(&self.game.id)
    }

    pub fn validate(&self) -> Result<()> {
        parse_game_id(&self.game.id)?;
        if self.game.name.trim().is_empty() {
            bail!("game.name cannot be empty");
        }
        if self.game.version.trim().is_empty() {
            bail!("game.version cannot be empty");
        }
        if self.build.root.trim().is_empty() {
            bail!("build.root cannot be empty");
        }
        if self.targets.is_empty() && self.runtime.profile != RuntimeProfile::Web {
            bail!("at least one target must be defined in [targets.<platform>]");
        }
        for (target, cfg) in &self.targets {
            validate_safe_rel_path(&cfg.entrypoint)
                .with_context(|| format!("invalid entrypoint for target `{target}`"))?;
        }
        Ok(())
    }
}

pub fn parse_game_id(game_id: &str) -> Result<(&str, &str)> {
    let mut parts = game_id.split('/');
    let publisher = parts.next().unwrap_or_default();
    let slug = parts.next().unwrap_or_default();
    if parts.next().is_some() || !is_valid_slug_part(publisher) || !is_valid_slug_part(slug) {
        bail!(
            "invalid game.id `{game_id}`; expected `<publisher>/<slug>` using [a-z0-9-_]"
        );
    }
    Ok((publisher, slug))
}

fn is_valid_slug_part(part: &str) -> bool {
    !part.is_empty()
        && part
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

pub fn validate_safe_rel_path(rel: &str) -> Result<()> {
    if rel.is_empty() {
        bail!("path cannot be empty");
    }
    if rel.starts_with('/') || rel.starts_with('\\') || rel.contains('\\') {
        bail!("path `{rel}` must use relative forward-slash notation");
    }
    if rel.as_bytes().get(1) == Some(&b':') {
        bail!("path `{rel}` cannot contain drive prefix");
    }
    for segment in rel.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            bail!("path `{rel}` contains forbidden segment `{segment}`");
        }
        if segment.contains(':') {
            bail!("path `{rel}` contains illegal `:` character in `{segment}`");
        }
        let upper = segment
            .split('.')
            .next()
            .unwrap_or(segment)
            .to_ascii_uppercase();
        if matches!(
            upper.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "COM1" | "COM2" | "COM3" | "COM4" | "COM5"
                | "COM6" | "COM7" | "COM8" | "COM9" | "LPT1" | "LPT2" | "LPT3" | "LPT4"
                | "LPT5" | "LPT6" | "LPT7" | "LPT8" | "LPT9"
        ) {
            bail!("path `{rel}` contains reserved Windows device name `{segment}`");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trip_and_validation() {
        let raw = r#"
[game]
id = "indie-lab/nebula-drift"
name = "Nebula Drift"
version = "0.1.0"

[build]
root = "./dist"

[targets.windows-x86_64]
entrypoint = "NebulaDrift.exe"
"#;
        let parsed = OpenLauncherConfig::from_toml_str(raw).unwrap();
        assert_eq!(parsed.publisher_and_slug().unwrap(), ("indie-lab", "nebula-drift"));
        let serialized = parsed.to_toml_pretty().unwrap();
        let reparsed = OpenLauncherConfig::from_toml_str(&serialized).unwrap();
        assert_eq!(parsed, reparsed);
    }

    #[test]
    fn rejects_traversal_entrypoint() {
        let raw = r#"
[game]
id = "indie-lab/nebula-drift"
name = "Nebula Drift"
version = "0.1.0"

[targets.windows-x86_64]
entrypoint = "../evil.exe"
"#;
        assert!(OpenLauncherConfig::from_toml_str(raw).is_err());
    }
}
