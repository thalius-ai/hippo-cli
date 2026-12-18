//! Cloud drives that already sync to this computer through the vendor's own app
//! (Google Drive, OneDrive, Dropbox, iCloud Drive, Box and others). hippo only
//! reads those local folders: it never talks to the vendor's API.

use std::collections::BTreeSet;
use std::fs::Metadata;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudFolder {
    /// The service's name, e.g. "Google Drive".
    pub service: String,
    /// The account or organisation, when the folder name tells it.
    pub account: Option<String>,
    pub path: PathBuf,
}

impl CloudFolder {
    pub fn label(&self) -> String {
        match &self.account {
            Some(a) => format!("{} ({a})", self.service),
            None => self.service.clone(),
        }
    }
}

/// The cloud folders of the signed-in user of this computer.
pub fn discover() -> Vec<CloudFolder> {
    let Some(dirs) = directories::BaseDirs::new() else {
        return Vec::new();
    };
    let mut found = discover_in(dirs.home_dir());
    // Windows: OneDrive tells where its folders are; they can sit outside the home folder.
    if cfg!(windows) {
        for (var, account) in [
            ("OneDriveConsumer", "Personal"),
            ("OneDriveCommercial", "Work or school"),
        ] {
            let Some(path) = std::env::var_os(var).map(PathBuf::from) else {
                continue;
            };
            if path.is_dir() && !found.iter().any(|c| c.path == path) {
                found.retain(|c| !(c.service == "OneDrive" && c.account.is_none()));
                found.push(CloudFolder {
                    service: "OneDrive".into(),
                    account: Some(account.into()),
                    path,
                });
            }
        }
        found.sort_by_key(|c| c.label().to_lowercase());
    }
    found
}

/// The cloud folders under one home folder.
pub fn discover_in(home: &Path) -> Vec<CloudFolder> {
    let mut found: Vec<CloudFolder> = Vec::new();

    // macOS 12.3 and later: every sync app gets a folder here, named <App>-<account>.
    if let Ok(rd) = std::fs::read_dir(home.join("Library/CloudStorage")) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || !e.path().is_dir() {
                continue;
            }
            let (app, rest) = match name.split_once('-') {
                Some((a, r)) => (a, Some(r)),
                None => (name.as_str(), None),
            };
            let service = service_name(app);
            let account = rest
                .filter(|r| !r.is_empty() && !r.eq_ignore_ascii_case(app))
                .map(str::to_string);
            found.push(CloudFolder {
                service,
                account,
                path: e.path(),
            });
        }
    }

    let icloud = home.join("Library/Mobile Documents/com~apple~CloudDocs");
    if icloud.is_dir() {
        found.push(CloudFolder {
            service: "iCloud Drive".into(),
            account: None,
            path: icloud,
        });
    }

    // Dropbox writes where its folders are, on every system.
    for file in [".dropbox/info.json", ".config/dropbox/info.json"] {
        let Ok(text) = std::fs::read_to_string(home.join(file)) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        for (key, account) in [("personal", "Personal"), ("business", "Business")] {
            if let Some(p) = v
                .get(key)
                .and_then(|a| a.get("path"))
                .and_then(|p| p.as_str())
            {
                found.push(CloudFolder {
                    service: "Dropbox".into(),
                    account: Some(account.into()),
                    path: PathBuf::from(p),
                });
            }
        }
    }

    // Folders in the home folder: older installs, mirror mode and the Linux clients.
    for (dir, service) in [
        ("Dropbox", "Dropbox"),
        ("OneDrive", "OneDrive"),
        ("Google Drive", "Google Drive"),
        ("My Drive", "Google Drive"),
        ("iCloudDrive", "iCloud Drive"),
        ("Box", "Box"),
    ] {
        found.push(CloudFolder {
            service: service.into(),
            account: None,
            path: home.join(dir),
        });
    }

    // One row per real folder: ~/Dropbox is often a link into Library/CloudStorage.
    let mut seen = BTreeSet::new();
    found.retain(|c| match std::fs::canonicalize(&c.path) {
        Ok(real) => real.is_dir() && seen.insert(real),
        Err(_) => false,
    });
    found.sort_by_key(|c| c.label().to_lowercase());
    found
}

fn service_name(app: &str) -> String {
    match app {
        "GoogleDrive" => "Google Drive".into(),
        "OneDrive" => "OneDrive".into(),
        "Dropbox" => "Dropbox".into(),
        "Box" => "Box".into(),
        "iCloudDrive" => "iCloud Drive".into(),
        "ProtonDrive" => "Proton Drive".into(),
        other => other.to_string(),
    }
}

/// True when the file's content is not on this computer yet: the cloud app shows a
/// placeholder and downloads the file when something reads it.
///
/// Only macOS marks such files in a way hippo can trust. Elsewhere this is always false.
pub fn online_only(meta: &Metadata) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        const SF_DATALESS: u32 = 0x4000_0000;
        meta.st_flags() & SF_DATALESS != 0
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = meta;
        false
    }
}

/// True for the small link files Google Drive keeps in place of Google Docs, Sheets,
/// Slides and the like: they hold an address, not the document.
pub fn link_file(path: &Path) -> bool {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    matches!(
        ext.as_str(),
        "gdoc"
            | "gsheet"
            | "gslides"
            | "gform"
            | "gdraw"
            | "gmap"
            | "gsite"
            | "gjam"
            | "gscript"
            | "gtable"
            | "gvid"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hippo-clouds-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn finds_macos_cloud_storage_folders() {
        let h = home("mac");
        for d in [
            "Library/CloudStorage/GoogleDrive-ann@acme.com",
            "Library/CloudStorage/OneDrive-Personal",
            "Library/CloudStorage/OneDrive-Acme AB",
            "Library/CloudStorage/Dropbox",
            "Library/CloudStorage/Box-Box",
            "Library/CloudStorage/Nextcloud-ann@cloud.acme.com",
            "Library/Mobile Documents/com~apple~CloudDocs",
        ] {
            std::fs::create_dir_all(h.join(d)).unwrap();
        }
        std::fs::write(h.join("Library/CloudStorage/.DS_Store"), "x").unwrap();
        let labels: Vec<String> = discover_in(&h).iter().map(CloudFolder::label).collect();
        assert_eq!(
            labels,
            [
                "Box",
                "Dropbox",
                "Google Drive (ann@acme.com)",
                "iCloud Drive",
                "Nextcloud (ann@cloud.acme.com)",
                "OneDrive (Acme AB)",
                "OneDrive (Personal)",
            ]
        );
        std::fs::remove_dir_all(h).unwrap();
    }

    #[test]
    fn finds_dropbox_from_its_info_file_and_home_folders() {
        let h = home("linux");
        let work = h.join("Work Dropbox");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::create_dir_all(h.join(".dropbox")).unwrap();
        std::fs::create_dir_all(h.join("OneDrive")).unwrap();
        std::fs::write(
            h.join(".dropbox/info.json"),
            serde_json::json!({
                "business": { "path": work },
                "personal": { "path": h.join("gone") }
            })
            .to_string(),
        )
        .unwrap();
        let found = discover_in(&h);
        let labels: Vec<String> = found.iter().map(CloudFolder::label).collect();
        assert_eq!(labels, ["Dropbox (Business)", "OneDrive"]);
        assert_eq!(found[0].path, work);
        std::fs::remove_dir_all(h).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_the_same_folder_is_listed_once() {
        let h = home("dedup");
        let real = h.join("Library/CloudStorage/Dropbox");
        std::fs::create_dir_all(&real).unwrap();
        std::os::unix::fs::symlink(&real, h.join("Dropbox")).unwrap();
        assert_eq!(discover_in(&h).len(), 1);
        std::fs::remove_dir_all(h).unwrap();
    }

    #[test]
    fn nothing_found_is_empty() {
        let h = home("none");
        assert!(discover_in(&h).is_empty());
        std::fs::remove_dir_all(h).unwrap();
    }

    #[test]
    fn knows_google_link_files() {
        assert!(link_file(Path::new("Plan.gdoc")));
        assert!(link_file(Path::new("Budget.GSHEET")));
        assert!(!link_file(Path::new("Plan.docx")));
    }
}
