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

/// Places the system names outside the home folder (on Windows, for now).
#[derive(Debug, Clone, Default)]
pub struct Hints {
    /// More Dropbox `info.json` files: on Windows in %LOCALAPPDATA%\Dropbox and %APPDATA%\Dropbox.
    pub dropbox_info: Vec<PathBuf>,
    /// OneDrive folders and their account: %OneDriveCommercial%, %OneDriveConsumer%, %OneDrive%.
    pub onedrive: Vec<(Option<String>, PathBuf)>,
    /// Drives and their names, e.g. `G:\` named "Google Drive".
    pub drives: Vec<(PathBuf, String)>,
}

/// The cloud folders of the signed-in user of this computer.
pub fn discover() -> Vec<CloudFolder> {
    let Some(dirs) = directories::BaseDirs::new() else {
        return Vec::new();
    };
    discover_in(dirs.home_dir(), &system_hints())
}

#[cfg(windows)]
fn system_hints() -> Hints {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let mut h = Hints::default();
    for base in ["LOCALAPPDATA", "APPDATA"] {
        if let Some(dir) = var(base) {
            h.dropbox_info.push(dir.join("Dropbox").join("info.json"));
        }
    }
    for (name, account) in [
        ("OneDriveCommercial", Some("Work or school")),
        ("OneDriveConsumer", Some("Personal")),
        ("OneDrive", None),
    ] {
        if let Some(path) = var(name) {
            h.onedrive.push((account.map(str::to_string), path));
        }
    }
    h.drives = windows::named_drives();
    h
}

#[cfg(not(windows))]
fn system_hints() -> Hints {
    Hints::default()
}

/// The cloud folders under one home folder, plus those the system names in `hints`.
pub fn discover_in(home: &Path, hints: &Hints) -> Vec<CloudFolder> {
    let mut found: Vec<CloudFolder> = Vec::new();
    let mut add = |service: &str, account: Option<String>, path: PathBuf| {
        found.push(CloudFolder {
            service: service.into(),
            account,
            path,
        })
    };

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
            let account = rest
                .filter(|r| !r.is_empty() && !r.eq_ignore_ascii_case(app))
                .map(str::to_string);
            add(&service_name(app), account, e.path());
        }
    }
    add(
        "iCloud Drive",
        None,
        home.join("Library/Mobile Documents/com~apple~CloudDocs"),
    );

    // Windows: Google Drive for desktop shows up as a drive named "Google Drive".
    for (path, name) in &hints.drives {
        if name.trim().eq_ignore_ascii_case("Google Drive") {
            add("Google Drive", None, path.clone());
        }
    }
    // Windows: OneDrive says where its folders are; they can sit outside the home folder.
    for (account, path) in &hints.onedrive {
        add("OneDrive", account.clone(), path.clone());
    }

    // Dropbox writes where its folders are, on every system.
    let info_files = [
        home.join(".dropbox/info.json"),
        home.join(".config/dropbox/info.json"),
    ];
    for file in info_files.iter().chain(&hints.dropbox_info) {
        let Ok(text) = std::fs::read_to_string(file) else {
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
                add("Dropbox", Some(account.into()), PathBuf::from(p));
            }
        }
    }

    // Folders in the home folder: older installs, mirror mode, Windows and the Linux clients.
    for (dir, service) in [
        ("Dropbox", "Dropbox"),
        ("OneDrive", "OneDrive"),
        ("Google Drive", "Google Drive"),
        ("My Drive", "Google Drive"),
        ("iCloudDrive", "iCloud Drive"),
        ("Box", "Box"),
    ] {
        add(service, None, home.join(dir));
    }

    // One row per real folder, and the first (most precise) one wins: ~/Dropbox is often
    // a link into Library/CloudStorage, and %OneDrive% is the same as %OneDriveConsumer%.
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

/// macOS file flag (`st_flags`) that the File Provider apps (iCloud Drive, Google Drive,
/// OneDrive, Dropbox, Box) set on a file whose content is still in the cloud.
pub const SF_DATALESS: u32 = 0x4000_0000;
/// Windows file attributes of a cloud placeholder (OneDrive, Google Drive, Dropbox,
/// iCloud): reading or opening the file makes the cloud app download it first.
pub const FILE_ATTRIBUTE_OFFLINE: u32 = 0x0000_1000;
pub const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;
pub const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;

/// True when macOS file flags say the content is not on this computer.
pub fn dataless(st_flags: u32) -> bool {
    st_flags & SF_DATALESS != 0
}

/// True when Windows file attributes say the content is not on this computer.
pub fn placeholder(attributes: u32) -> bool {
    attributes
        & (FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_RECALL_ON_OPEN
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
        != 0
}

/// What the file system says about a path, from its metadata only. hippo never opens
/// or reads a file to find out, so asking never makes a cloud app download it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Peek {
    pub is_dir: bool,
    /// The file's size, also when its content is online only.
    pub len: u64,
    /// The content is not on this computer yet: the cloud app downloads it when read.
    pub online_only: bool,
}

/// Looks at a path without opening it (links are followed). None when it does not exist.
pub fn peek(path: &Path) -> Option<Peek> {
    #[cfg(windows)]
    if let Some(p) = windows::peek(path) {
        return Some(p);
    }
    // macOS and Linux: stat() reads the inode only; it never makes a cloud app download.
    let meta = std::fs::metadata(path).ok()?;
    Some(Peek {
        is_dir: meta.is_dir(),
        len: meta.len(),
        online_only: meta.is_file() && online_only(&meta),
    })
}

/// The size of a file whose content is online only; None for a file on this computer.
pub fn online_size(path: &Path) -> Option<u64> {
    peek(path).filter(|p| p.online_only).map(|p| p.len)
}

/// True when the file's content is not on this computer yet (macOS and Windows).
/// On Linux no sync app marks such files in a way hippo can trust: always false.
pub fn online_only(meta: &Metadata) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        dataless(meta.st_flags())
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        placeholder(meta.file_attributes())
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = meta;
        false
    }
}

#[cfg(windows)]
mod windows {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};

    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, GetDriveTypeW,
        GetFileAttributesExW, GetFileExInfoStandard, GetLogicalDrives, GetVolumeInformationW,
        WIN32_FILE_ATTRIBUTE_DATA,
    };

    use super::{Peek, placeholder};

    /// GetDriveTypeW: a fixed disk. Google Drive for desktop mounts its drive as one.
    const DRIVE_FIXED: u32 = 3;

    fn wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(Some(0)).collect()
    }

    /// GetFileAttributesExW reads the attributes and the size without opening the file,
    /// so a placeholder stays a placeholder. For a link (other than a cloud placeholder)
    /// it returns None and the caller follows the link with std::fs::metadata.
    pub fn peek(path: &Path) -> Option<Peek> {
        let name = wide(path.as_os_str());
        let mut data = WIN32_FILE_ATTRIBUTE_DATA::default();
        // SAFETY: `name` is NUL-terminated and outlives the call; GetFileExInfoStandard
        // fills a WIN32_FILE_ATTRIBUTE_DATA, which is what `data` is.
        let ok = unsafe {
            GetFileAttributesExW(
                name.as_ptr(),
                GetFileExInfoStandard,
                (&mut data as *mut WIN32_FILE_ATTRIBUTE_DATA).cast(),
            )
        };
        if ok == 0 {
            return None;
        }
        let attrs = data.dwFileAttributes;
        let online = placeholder(attrs);
        if attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0 && !online {
            return None;
        }
        let is_dir = attrs & FILE_ATTRIBUTE_DIRECTORY != 0;
        Some(Peek {
            is_dir,
            len: (u64::from(data.nFileSizeHigh) << 32) | u64::from(data.nFileSizeLow),
            online_only: online && !is_dir,
        })
    }

    /// The fixed drives and their names. Removable, optical and network drives are not
    /// asked, so an empty card reader or a lost network share never stalls the list.
    pub fn named_drives() -> Vec<(PathBuf, String)> {
        // SAFETY: takes no arguments and only returns a bit mask.
        let mask = unsafe { GetLogicalDrives() };
        let mut out = Vec::new();
        for (i, letter) in ('A'..='Z').enumerate() {
            if mask & (1 << i) == 0 {
                continue;
            }
            let root = PathBuf::from(format!("{letter}:\\"));
            let root_w = wide(root.as_os_str());
            // SAFETY: a NUL-terminated wide string that outlives the call.
            if unsafe { GetDriveTypeW(root_w.as_ptr()) } != DRIVE_FIXED {
                continue;
            }
            let mut label = [0u16; 261];
            // SAFETY: the buffer and its length match; the other answers are not asked for.
            let ok = unsafe {
                GetVolumeInformationW(
                    root_w.as_ptr(),
                    label.as_mut_ptr(),
                    label.len() as u32,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    0,
                )
            };
            if ok != 0 {
                let n = label.iter().position(|&c| c == 0).unwrap_or(label.len());
                out.push((root, String::from_utf16_lossy(&label[..n])));
            }
        }
        out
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

    fn labels(found: &[CloudFolder]) -> Vec<String> {
        found.iter().map(CloudFolder::label).collect()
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
        assert_eq!(
            labels(&discover_in(&h, &Hints::default())),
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
        let found = discover_in(&h, &Hints::default());
        assert_eq!(labels(&found), ["Dropbox (Business)", "OneDrive"]);
        assert_eq!(found[0].path, work);
        std::fs::remove_dir_all(h).unwrap();
    }

    /// The Windows places, with fake folders standing in for the drive and %APPDATA%.
    #[test]
    fn finds_windows_places_from_hints() {
        let h = home("win");
        let g = h.join("G-drive");
        let personal = h.join("OneDrive");
        let work = h.join("OneDrive - Acme AB");
        let appdata = h.join("AppData/Local/Dropbox");
        let dropbox = h.join("Dropbox");
        for d in [
            &g,
            &personal,
            &work,
            &appdata,
            &dropbox,
            &h.join("iCloudDrive"),
        ] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::create_dir_all(h.join("D-drive")).unwrap();
        std::fs::write(
            appdata.join("info.json"),
            serde_json::json!({ "personal": { "path": dropbox } }).to_string(),
        )
        .unwrap();
        let hints = Hints {
            dropbox_info: vec![appdata.join("info.json")],
            onedrive: vec![
                (Some("Work or school".into()), work.clone()),
                (Some("Personal".into()), personal.clone()),
                // %OneDrive% names the personal folder again: listed once.
                (None, personal.clone()),
            ],
            drives: vec![
                (g.clone(), "Google Drive".into()),
                (h.join("D-drive"), "Data".into()),
            ],
        };
        let found = discover_in(&h, &hints);
        assert_eq!(
            labels(&found),
            [
                "Dropbox (Personal)",
                "Google Drive",
                "iCloud Drive",
                "OneDrive (Personal)",
                "OneDrive (Work or school)",
            ]
        );
        assert_eq!(found[1].path, g);
        assert_eq!(found[3].path, personal);
        std::fs::remove_dir_all(h).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_the_same_folder_is_listed_once() {
        let h = home("dedup");
        let real = h.join("Library/CloudStorage/Dropbox");
        std::fs::create_dir_all(&real).unwrap();
        std::os::unix::fs::symlink(&real, h.join("Dropbox")).unwrap();
        assert_eq!(discover_in(&h, &Hints::default()).len(), 1);
        std::fs::remove_dir_all(h).unwrap();
    }

    #[test]
    fn nothing_found_is_empty() {
        let h = home("none");
        assert!(discover_in(&h, &Hints::default()).is_empty());
        std::fs::remove_dir_all(h).unwrap();
    }

    #[test]
    fn knows_google_link_files() {
        assert!(link_file(Path::new("Plan.gdoc")));
        assert!(link_file(Path::new("Budget.GSHEET")));
        assert!(!link_file(Path::new("Plan.docx")));
    }

    #[test]
    fn macos_dataless_flag_means_online_only() {
        assert!(dataless(SF_DATALESS));
        // UF_HIDDEN | SF_DATALESS, as Finder sees some iCloud files.
        assert!(dataless(0x8000 | SF_DATALESS));
        assert!(!dataless(0));
        // UF_COMPRESSED and UF_TRACKED: on the disk.
        assert!(!dataless(0x20 | 0x40));
    }

    #[test]
    fn windows_placeholder_attributes_mean_online_only() {
        const ARCHIVE: u32 = 0x20;
        const PINNED: u32 = 0x0008_0000;
        const UNPINNED: u32 = 0x0010_0000;
        // OneDrive "online-only": unpinned and recalled on data access.
        assert!(placeholder(
            ARCHIVE | UNPINNED | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
        ));
        assert!(placeholder(FILE_ATTRIBUTE_RECALL_ON_OPEN));
        assert!(placeholder(FILE_ATTRIBUTE_OFFLINE));
        // "Always keep on this device" and "available on this device".
        assert!(!placeholder(ARCHIVE | PINNED));
        assert!(!placeholder(ARCHIVE));
    }

    #[test]
    fn peek_reads_a_local_file_without_calling_it_online() {
        let h = home("peek");
        let f = h.join("a.pdf");
        std::fs::write(&f, "12345").unwrap();
        let p = peek(&f).unwrap();
        assert!(!p.is_dir && !p.online_only);
        assert_eq!(p.len, 5);
        assert_eq!(online_size(&f), None);
        assert!(peek(&h).unwrap().is_dir);
        assert!(peek(&h.join("missing")).is_none());
        std::fs::remove_dir_all(h).unwrap();
    }
}
