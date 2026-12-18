//! Token storage: the macOS Keychain on macOS; elsewhere, and when the Keychain
//! is unavailable, a file only the user can read (see `config::secrets_dir`).
//! On Linux the file is 0600 in a 0700 directory. On Windows it sits in the local,
//! non-roaming profile (%LOCALAPPDATA%\thalius\hippo\data), whose default permissions
//! let only that user, SYSTEM and Administrators read it; hippo does not change them.
//! `HIPPO_TOKEN_STORE=file` forces the file.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::config::secrets_dir;
use crate::error::{Error, Result};

#[cfg(target_os = "macos")]
const KEYRING_SERVICE: &str = "hippo-cli";

#[derive(Clone, Serialize, Deserialize)]
pub struct Tokens {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    /// Unix seconds.
    pub expires_at: u64,
    #[serde(default)]
    pub scope: Option<String>,
    pub client_id: String,
    pub issuer: String,
    pub resource: String,
}

impl std::fmt::Debug for Tokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tokens")
            .field("expires_at", &self.expires_at)
            .field("scope", &self.scope)
            .field("issuer", &self.issuer)
            .finish_non_exhaustive()
    }
}

impl Tokens {
    pub fn expires_soon(&self) -> bool {
        now() + 60 >= self.expires_at
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Keychain,
    File,
}

impl std::fmt::Display for Backend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Backend::Keychain => "macOS Keychain",
            Backend::File => "private file",
        })
    }
}

#[derive(Debug, Clone)]
pub struct TokenStore {
    account: String,
    prefix: &'static str,
}

impl TokenStore {
    pub fn new(account: impl Into<String>) -> Self {
        Self {
            account: account.into(),
            prefix: "tokens",
        }
    }

    /// A store for another kind of secret (for example an AI provider key),
    /// kept apart from the sign-in: keychain account `<prefix>-<name>`, file `<prefix>-<name>.json`.
    pub fn secret(prefix: &'static str, name: impl Into<String>) -> Self {
        Self {
            account: name.into(),
            prefix,
        }
    }

    fn keychain_account(&self) -> String {
        if self.prefix == "tokens" {
            self.account.clone()
        } else {
            format!("{}-{}", self.prefix, self.account)
        }
    }

    fn force_file() -> bool {
        std::env::var("HIPPO_TOKEN_STORE")
            .map(|v| v == "file")
            .unwrap_or(false)
    }

    fn file_path(&self) -> Result<std::path::PathBuf> {
        let safe: String = self
            .account
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        Ok(secrets_dir()?.join(format!("{}-{safe}.json", self.prefix)))
    }

    pub async fn load_raw(&self) -> Result<Option<String>> {
        if !Self::force_file() {
            let account = self.keychain_account();
            let found = tokio::task::spawn_blocking(move || keyring_get(&account))
                .await
                .map_err(|e| Error::Storage(e.to_string()))?;
            if let Ok(Some(raw)) = found {
                return Ok(Some(raw));
            }
        }
        match std::fs::read_to_string(self.file_path()?) {
            Ok(raw) => Ok(Some(raw)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Saves to the keychain when possible; returns where it went.
    pub async fn save_raw(&self, raw: &str) -> Result<Backend> {
        if !Self::force_file() {
            let account = self.keychain_account();
            let value = raw.to_string();
            let ok = tokio::task::spawn_blocking(move || keyring_set(&account, &value))
                .await
                .map_err(|e| Error::Storage(e.to_string()))?;
            if ok.is_ok() {
                let _ = std::fs::remove_file(self.file_path()?);
                return Ok(Backend::Keychain);
            }
        }
        write_private(&self.file_path()?, raw.as_bytes())?;
        Ok(Backend::File)
    }

    pub async fn load(&self) -> Result<Option<Tokens>> {
        Ok(self
            .load_raw()
            .await?
            .and_then(|raw| serde_json::from_str(&raw).ok()))
    }

    pub async fn save(&self, tokens: &Tokens) -> Result<Backend> {
        self.save_raw(&serde_json::to_string(tokens)?).await
    }

    pub async fn delete(&self) -> Result<()> {
        let account = self.keychain_account();
        let _ = tokio::task::spawn_blocking(move || keyring_delete(&account)).await;
        match std::fs::remove_file(self.file_path()?) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg(target_os = "macos")]
fn keyring_get(account: &str) -> std::result::Result<Option<String>, keyring::Error> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, account)?;
    match entry.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(target_os = "macos")]
fn keyring_set(account: &str, value: &str) -> std::result::Result<(), keyring::Error> {
    keyring::Entry::new(KEYRING_SERVICE, account)?.set_password(value)
}

#[cfg(target_os = "macos")]
fn keyring_delete(account: &str) -> std::result::Result<(), keyring::Error> {
    match keyring::Entry::new(KEYRING_SERVICE, account)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e),
    }
}

#[cfg(not(target_os = "macos"))]
fn keyring_get(_: &str) -> std::result::Result<Option<String>, String> {
    Ok(None)
}

#[cfg(not(target_os = "macos"))]
fn keyring_set(_: &str, _: &str) -> std::result::Result<(), String> {
    Err("no keychain on this system".into())
}

#[cfg(not(target_os = "macos"))]
fn keyring_delete(_: &str) -> std::result::Result<(), String> {
    Ok(())
}

/// Writes a file only the current user can read: 0600 in a 0700 directory on Unix.
/// On Windows the file inherits the permissions of its folder in the user's profile.
pub fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
        }
    }
    let tmp = path.with_extension("tmp");
    {
        use std::io::Write;
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_never_prints_tokens() {
        let t = Tokens {
            access_token: "secret-access".into(),
            refresh_token: Some("secret-refresh".into()),
            expires_at: 1,
            scope: None,
            client_id: "c".into(),
            issuer: "i".into(),
            resource: "r".into(),
        };
        let s = format!("{t:?}");
        assert!(!s.contains("secret"));
    }

    #[test]
    fn private_file_is_0600() {
        let dir = std::env::temp_dir().join(format!("hippo-test-{}", now()));
        let path = dir.join("t.json");
        write_private(&path, b"{}").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The file store (Windows and Linux) writes the sign-in under HIPPO_CONFIG_DIR,
    /// reads it back, replaces it and deletes it.
    #[cfg(not(target_os = "macos"))]
    #[tokio::test]
    async fn file_store_round_trip() {
        let dir = std::env::temp_dir().join(format!("hippo-store-{}", std::process::id()));
        // SAFETY: the only test in this crate that touches the environment.
        unsafe { std::env::set_var("HIPPO_CONFIG_DIR", &dir) };
        let store = TokenStore::new("default@example.com");
        assert!(store.load().await.unwrap().is_none());
        let mut t = Tokens {
            access_token: "a1".into(),
            refresh_token: Some("r1".into()),
            expires_at: 10,
            scope: Some("read ingest".into()),
            client_id: "c".into(),
            issuer: "https://example.com".into(),
            resource: "https://example.com/api/v1".into(),
        };
        assert_eq!(store.save(&t).await.unwrap(), Backend::File);
        let path = dir.join("tokens-default_example.com.json");
        assert!(path.is_file(), "{} missing", path.display());
        assert_eq!(store.load().await.unwrap().unwrap().access_token, "a1");
        // Saving again replaces the file (rename over an existing file on Windows).
        t.access_token = "a2".into();
        store.save(&t).await.unwrap();
        assert_eq!(store.load().await.unwrap().unwrap().access_token, "a2");
        assert!(!dir.join("tokens-default_example.com.tmp").exists());
        store.delete().await.unwrap();
        assert!(!path.exists());
        unsafe { std::env::remove_var("HIPPO_CONFIG_DIR") };
        std::fs::remove_dir_all(dir).unwrap();
    }
}
