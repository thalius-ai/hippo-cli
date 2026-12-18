use std::collections::BTreeMap;
use std::path::PathBuf;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::{Error, Result};

pub const DEFAULT_API_URL: &str = "https://hippocampus.thalius.ai/api/v1";
/// Name shown to the person on the consent page and in "Connect to your AI".
/// The authorization server refuses names that pose as Hippocampus or Thalius.
pub const CLIENT_NAME: &str = "hippo CLI";
pub const SCOPES: &str = "read ingest";
pub const USER_AGENT: &str = concat!("hippo-cli/", env!("CARGO_PKG_VERSION"));

/// Where the CLI talks to and which sign-in profile it uses.
#[derive(Debug, Clone)]
pub struct Settings {
    pub api_url: Url,
    pub profile: String,
}

impl Settings {
    /// Reads `HIPPO_API_URL` and `HIPPO_PROFILE`; both optional.
    pub fn from_env(profile: Option<String>) -> Result<Self> {
        let raw = std::env::var("HIPPO_API_URL").unwrap_or_else(|_| DEFAULT_API_URL.to_string());
        let api_url = parse_api_url(&raw)?;
        let profile = profile
            .or_else(|| std::env::var("HIPPO_PROFILE").ok())
            .unwrap_or_else(|| "default".to_string());
        if !profile
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            || profile.len() > 40
        {
            return Err(Error::InvalidInput(
                "A profile name uses letters, digits, - and _ only (40 at most).".into(),
            ));
        }
        Ok(Self { api_url, profile })
    }

    /// The account key in the keychain and in the config file.
    pub fn account_key(&self) -> String {
        format!(
            "{}@{}",
            self.profile,
            self.api_url.host_str().unwrap_or("local")
        )
    }
}

/// Only https, or http on the loopback address for local testing.
pub fn parse_api_url(raw: &str) -> Result<Url> {
    let mut url = Url::parse(raw.trim())
        .map_err(|_| Error::InvalidInput(format!("Not a valid API address: {raw}")))?;
    let loopback = matches!(
        url.host_str(),
        Some("127.0.0.1") | Some("localhost") | Some("[::1]")
    );
    if url.scheme() != "https" && !(url.scheme() == "http" && loopback) {
        return Err(Error::InvalidInput(
            "The API address must start with https://".into(),
        ));
    }
    if !url.path().ends_with('/') {
        let p = format!("{}/", url.path());
        url.set_path(&p);
    }
    Ok(url)
}

pub fn dirs() -> Result<ProjectDirs> {
    ProjectDirs::from("ai", "thalius", "hippo")
        .ok_or_else(|| Error::Storage("no home directory found".into()))
}

pub fn config_dir() -> Result<PathBuf> {
    if let Ok(dir) = std::env::var("HIPPO_CONFIG_DIR") {
        return Ok(PathBuf::from(dir));
    }
    Ok(dirs()?.config_dir().to_path_buf())
}

/// Where the sign-in and AI keys go when they are not in the Keychain. On Windows the
/// local, non-roaming profile (%LOCALAPPDATA%\thalius\hippo\data), so they never follow
/// a roaming profile to other computers; elsewhere the config directory.
/// HIPPO_CONFIG_DIR overrides both.
pub fn secrets_dir() -> Result<PathBuf> {
    if let Ok(dir) = std::env::var("HIPPO_CONFIG_DIR") {
        return Ok(PathBuf::from(dir));
    }
    Ok(default_secrets_dir(&dirs()?))
}

fn default_secrets_dir(dirs: &ProjectDirs) -> PathBuf {
    if cfg!(windows) {
        dirs.data_local_dir().to_path_buf()
    } else {
        dirs.config_dir().to_path_buf()
    }
}

/// Non-secret state: the registered public client id per authorization server.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ConfigFile {
    #[serde(default)]
    pub clients: BTreeMap<String, String>,
    #[serde(default)]
    pub last_update_check: Option<u64>,
    /// AI provider and model for chat (no keys here).
    #[serde(default)]
    pub ai: Option<crate::ai::AiChoice>,
}

impl ConfigFile {
    fn path() -> Result<PathBuf> {
        Ok(config_dir()?.join("config.json"))
    }

    pub fn load() -> Result<Self> {
        let path = Self::path()?;
        match std::fs::read(&path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        crate::store::write_private(&path, &serde_json::to_vec_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_url_needs_https() {
        assert!(parse_api_url("http://example.com/api/v1").is_err());
        assert!(parse_api_url("https://example.com/api/v1").is_ok());
        assert!(parse_api_url("http://127.0.0.1:8080/api/v1").is_ok());
        assert!(parse_api_url("file:///etc/passwd").is_err());
    }

    /// On Windows settings live in the roaming profile (%APPDATA%\thalius\hippo\config)
    /// and the sign-in in the local one (%LOCALAPPDATA%\thalius\hippo\data), as the
    /// README and the man page say.
    #[cfg(windows)]
    #[test]
    fn windows_dirs_are_appdata_and_localappdata() {
        let env = |k: &str| PathBuf::from(std::env::var_os(k).expect(k));
        let d = dirs().unwrap();
        assert_eq!(
            d.config_dir(),
            env("APPDATA").join("thalius").join("hippo").join("config")
        );
        assert_eq!(
            default_secrets_dir(&d),
            env("LOCALAPPDATA")
                .join("thalius")
                .join("hippo")
                .join("data")
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn secrets_stay_with_the_config_off_windows() {
        let d = dirs().unwrap();
        assert_eq!(default_secrets_dir(&d), d.config_dir());
    }

    #[test]
    fn api_url_gets_trailing_slash() {
        let u = parse_api_url("https://example.com/api/v1").unwrap();
        assert_eq!(u.as_str(), "https://example.com/api/v1/");
        assert_eq!(
            u.join("folders").unwrap().as_str(),
            "https://example.com/api/v1/folders"
        );
    }
}
