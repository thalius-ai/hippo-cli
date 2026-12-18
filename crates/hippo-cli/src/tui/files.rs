//! The local file picker of the Import view. It opens on the places to import from:
//! this folder, the home folder and the cloud drives that sync to this computer.
//! Move with the arrows, → into a folder, ← back up, Space to mark, Enter to import
//! what is marked. On Windows the places also list every drive.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use hippo_core::clouds::{self, CloudFolder};

use crate::ingest;

#[derive(Debug, Clone)]
pub struct FsEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub accepted: bool,
    /// A cloud file whose content is not on this computer yet.
    pub online_only: bool,
    /// A Google Docs link file: it holds an address, not the document.
    pub link_only: bool,
}

/// What is known about the marked files before an import starts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Download {
    pub total: usize,
    /// The files that are online only: importing them downloads them first.
    pub online: Vec<PathBuf>,
    pub bytes: u64,
}

impl Download {
    pub fn question(&self) -> String {
        format!(
            "{} of {} files are online only ({}). Enter downloads and imports them · x imports only the {} on this computer · Esc cancels",
            self.online.len(),
            self.total,
            size(self.bytes),
            self.total - self.online.len()
        )
    }
}

/// Finds the online-only files among `files`, using `online_bytes` to tell them
/// (it returns the file's size when its content is not on this computer).
pub fn download_of(files: &[PathBuf], online_bytes: impl Fn(&Path) -> Option<u64>) -> Download {
    let mut d = Download {
        total: files.len(),
        ..Default::default()
    };
    for f in files {
        if let Some(bytes) = online_bytes(f) {
            d.online.push(f.clone());
            d.bytes += bytes;
        }
    }
    d
}

pub fn size(bytes: u64) -> String {
    const MB: u64 = 1024 * 1024;
    if bytes >= 1024 * MB {
        format!("{:.1} GB", bytes as f64 / (1024 * MB) as f64)
    } else if bytes >= MB {
        format!("{} MB", bytes.div_ceil(MB))
    } else {
        format!("{} KB", bytes.div_ceil(1024).max(1))
    }
}

#[derive(Debug, Default)]
pub struct Picker {
    pub dir: PathBuf,
    pub entries: Vec<FsEntry>,
    pub sel: usize,
    pub marked: BTreeSet<PathBuf>,
    pub error: Option<String>,
    /// True while the list shows the places to import from, not a folder.
    pub at_sources: bool,
    /// The cloud drives found on this computer.
    pub clouds: Vec<CloudFolder>,
    /// Where `hippo cli` was started.
    pub start: PathBuf,
    /// Set while the import waits for the answer about online-only files.
    pub confirm: Option<Download>,
}

impl Picker {
    pub fn new(start: PathBuf, accepted: &[String]) -> Self {
        Self::with_clouds(start, clouds::discover(), accepted)
    }

    pub fn with_clouds(start: PathBuf, clouds: Vec<CloudFolder>, accepted: &[String]) -> Self {
        let mut p = Picker {
            dir: start.clone(),
            start,
            clouds,
            at_sources: true,
            ..Default::default()
        };
        p.load(accepted);
        p
    }

    /// Back to the list of places to import from.
    pub fn show_sources(&mut self, accepted: &[String]) {
        self.at_sources = true;
        self.sel = 0;
        self.load(accepted);
    }

    fn load_sources(&mut self) {
        let place = |name: String, path: PathBuf| FsEntry {
            name,
            path,
            is_dir: true,
            accepted: true,
            online_only: false,
            link_only: false,
        };
        self.entries.push(place(
            format!("This folder ({})", home_short(&self.start)),
            self.start.clone(),
        ));
        if let Some(home) = home_dir() {
            if home != self.start {
                self.entries.push(place("Home folder (~)".into(), home));
            }
        }
        for c in &self.clouds {
            self.entries.push(place(c.label(), c.path.clone()));
        }
        // Every drive (Windows), except one already listed as a cloud drive (Google Drive, G:).
        for (name, path) in drives() {
            if !self.clouds.iter().any(|c| c.path == path) {
                self.entries.push(place(name, path));
            }
        }
        self.sel = self.sel.min(self.entries.len().saturating_sub(1));
    }

    pub fn title(&self) -> String {
        if self.at_sources {
            return if self.clouds.is_empty() {
                "Import from · Enter opens · no Google Drive, OneDrive or Dropbox folder found on this computer".into()
            } else {
                "Import from · Enter opens".into()
            };
        }
        if self.marked.is_empty() {
            format!(
                "{} · Space marks files or folders, Enter imports",
                home_short(&self.dir)
            )
        } else {
            format!(
                "{} · {} marked · Enter imports",
                home_short(&self.dir),
                self.marked.len()
            )
        }
    }

    pub fn load(&mut self, accepted: &[String]) {
        self.error = None;
        self.entries.clear();
        if self.at_sources {
            return self.load_sources();
        }
        match std::fs::read_dir(&self.dir) {
            Ok(rd) => {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if name.starts_with('.') {
                        continue;
                    }
                    let path = e.path();
                    // Metadata only: looking at an online-only file never downloads it.
                    let peek = clouds::peek(&path);
                    let is_dir = peek.is_some_and(|p| p.is_dir);
                    // Office owner files, ~*.tmp, Thumbs.db, desktop.ini: never shown.
                    if !is_dir && ingest::temp_or_system(&path) {
                        continue;
                    }
                    let online_only = peek.is_some_and(|p| p.online_only);
                    let link_only = !is_dir && clouds::link_file(&path);
                    let accepted =
                        is_dir || (!link_only && ingest::refuse_type(&path, accepted).is_none());
                    self.entries.push(FsEntry {
                        name,
                        path,
                        is_dir,
                        accepted,
                        online_only,
                        link_only,
                    });
                }
            }
            Err(e) => self.error = Some(format!("Cannot open {}: {e}", self.dir.display())),
        }
        self.entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        self.sel = self.sel.min(self.entries.len().saturating_sub(1));
    }

    pub fn selected(&self) -> Option<&FsEntry> {
        self.entries.get(self.sel)
    }

    pub fn down(&mut self) {
        self.sel = (self.sel + 1).min(self.entries.len().saturating_sub(1));
    }

    pub fn up(&mut self) {
        self.sel = self.sel.saturating_sub(1);
    }

    /// Into the highlighted folder.
    pub fn enter(&mut self, accepted: &[String]) -> bool {
        match self.selected() {
            Some(e) if e.is_dir => {
                self.dir = e.path.clone();
                self.at_sources = false;
                self.sel = 0;
                self.load(accepted);
                true
            }
            _ => false,
        }
    }

    /// Up to the parent folder, keeping the folder we came from highlighted.
    pub fn back(&mut self, accepted: &[String]) {
        if self.at_sources {
            return;
        }
        // Leaving a cloud drive (or the top of the disk) returns to the places.
        if self.clouds.iter().any(|c| c.path == self.dir) || self.dir.parent().is_none() {
            let came_from = self.dir.clone();
            self.show_sources(accepted);
            if let Some(i) = self.entries.iter().position(|e| e.path == came_from) {
                self.sel = i;
            }
            return;
        }
        let Some(parent) = self.dir.parent().map(Path::to_path_buf) else {
            return;
        };
        let came_from = std::mem::replace(&mut self.dir, parent);
        self.sel = 0;
        self.load(accepted);
        if let Some(i) = self.entries.iter().position(|e| e.path == came_from) {
            self.sel = i;
        }
    }

    pub fn go(&mut self, dir: PathBuf, accepted: &[String]) {
        self.at_sources = false;
        self.dir = dir;
        self.sel = 0;
        self.load(accepted);
    }

    /// Marks or unmarks the highlighted file or folder; files of other types cannot be marked.
    pub fn toggle(&mut self) {
        let Some(e) = self.selected().cloned() else {
            return;
        };
        if !e.accepted || self.at_sources {
            return;
        }
        if !self.marked.remove(&e.path) {
            self.marked.insert(e.path);
        }
        self.down();
    }

    /// Marks every importable file in this folder (or unmarks them if all are marked).
    pub fn toggle_all(&mut self) {
        if self.at_sources {
            return;
        }
        let files: Vec<PathBuf> = self
            .entries
            .iter()
            .filter(|e| !e.is_dir && e.accepted)
            .map(|e| e.path.clone())
            .collect();
        if files.iter().all(|f| self.marked.contains(f)) {
            for f in &files {
                self.marked.remove(f);
            }
        } else {
            self.marked.extend(files);
        }
    }

    /// What Enter imports: the marked items, else the highlighted importable file.
    pub fn chosen(&self) -> Vec<PathBuf> {
        if !self.marked.is_empty() {
            return self.marked.iter().cloned().collect();
        }
        match self.selected() {
            Some(e) if !e.is_dir && e.accepted => vec![e.path.clone()],
            _ => vec![],
        }
    }
}

impl FsEntry {
    /// A short note after the name, for files that need a word of warning.
    pub fn note(&self) -> Option<&'static str> {
        if self.link_only {
            Some("link only: download it as PDF or Word in Google Drive first")
        } else if self.online_only {
            Some("online only")
        } else {
            None
        }
    }
}

/// The person's home folder: $HOME on macOS and Linux, %USERPROFILE% on Windows.
pub fn home_dir() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf())
}

pub fn home_short(p: &Path) -> String {
    if let Some(home) = home_dir() {
        if let Ok(rest) = p.strip_prefix(&home) {
            return if rest.as_os_str().is_empty() {
                "~".into()
            } else {
                Path::new("~").join(rest).display().to_string()
            };
        }
    }
    p.display().to_string()
}

/// Every drive letter on Windows; nothing elsewhere.
#[cfg(windows)]
fn drives() -> Vec<(String, PathBuf)> {
    // GetLogicalDrives only reads the drive list: no disk is touched, so an empty
    // card reader or DVD drive neither stalls nor raises a "no disk" dialog.
    // SAFETY: takes no arguments and only returns a bit mask.
    let mask = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() };
    ('A'..='Z')
        .enumerate()
        .filter(|(i, _)| mask & (1 << i) != 0)
        .map(|(_, letter)| (format!("{letter}:"), PathBuf::from(format!("{letter}:\\"))))
        .collect()
}

#[cfg(not(windows))]
fn drives() -> Vec<(String, PathBuf)> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_temporary_and_system_files() {
        let dir = std::env::temp_dir().join(format!("hippo-picker-temp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for f in [
            "Plan.pdf",
            "~$Plan.pdf",
            "~WRL0001.tmp",
            "Thumbs.db",
            ".DS_Store",
        ] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        let acc = vec!["pdf".to_string()];
        let mut p = Picker::with_clouds(dir.clone(), vec![], &acc);
        p.go(dir.clone(), &acc);
        let names: Vec<&str> = p.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Plan.pdf"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn marks_and_navigates() {
        let dir = std::env::temp_dir().join(format!("hippo-picker-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.pdf"), "x").unwrap();
        std::fs::write(dir.join("b.exe"), "x").unwrap();
        std::fs::write(dir.join("sub/c.md"), "x").unwrap();
        let acc = vec!["pdf".to_string(), "md".to_string()];
        let mut p = Picker::with_clouds(dir.clone(), vec![], &acc);
        assert!(p.at_sources);
        assert!(p.entries[0].name.starts_with("This folder"));
        p.toggle();
        assert!(p.marked.is_empty());
        assert!(p.enter(&acc));
        assert_eq!(p.entries[0].name, "sub");
        assert!(
            !p.entries
                .iter()
                .find(|e| e.name == "b.exe")
                .unwrap()
                .accepted
        );
        assert!(p.enter(&acc));
        assert_eq!(p.entries[0].name, "c.md");
        p.back(&acc);
        assert_eq!(p.selected().unwrap().name, "sub");
        p.toggle_all();
        assert_eq!(p.chosen(), vec![dir.join("a.pdf")]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn home_is_shortened() {
        let home = home_dir().expect("a home folder");
        assert_eq!(home_short(&home), "~");
        assert_eq!(
            home_short(&home.join("Documents")),
            Path::new("~").join("Documents").display().to_string()
        );
    }

    #[cfg(windows)]
    #[test]
    fn the_places_list_every_drive() {
        let acc = vec!["pdf".to_string()];
        let mut p = Picker::with_clouds(PathBuf::from("C:\\"), vec![], &acc);
        p.go(PathBuf::from("C:\\"), &acc);
        p.back(&acc);
        assert!(p.at_sources);
        // The drive we came from stays highlighted, and → goes back into it.
        assert_eq!(p.selected().unwrap().path, PathBuf::from("C:\\"));
        assert!(p.entries.iter().any(|e| e.name == "C:"));
        assert!(p.enter(&acc));
        assert_eq!(p.dir, PathBuf::from("C:\\"));
    }

    #[cfg(not(windows))]
    #[test]
    fn the_top_of_the_disk_returns_to_the_places() {
        let acc = vec!["pdf".to_string()];
        let mut p = Picker::with_clouds(PathBuf::from("/"), vec![], &acc);
        p.go(PathBuf::from("/"), &acc);
        p.back(&acc);
        assert!(p.at_sources);
    }

    #[test]
    fn lists_cloud_drives_and_returns_to_them() {
        let dir = std::env::temp_dir().join(format!("hippo-picker-cloud-{}", std::process::id()));
        let drive = dir.join("GoogleDrive-ann@acme.com");
        std::fs::create_dir_all(drive.join("My Drive")).unwrap();
        std::fs::write(drive.join("Plan.gdoc"), "{}").unwrap();
        let acc = vec!["pdf".to_string()];
        let cloud = CloudFolder {
            service: "Google Drive".into(),
            account: Some("ann@acme.com".into()),
            path: drive.clone(),
        };
        let mut p = Picker::with_clouds(dir.clone(), vec![cloud], &acc);
        assert_eq!(p.title(), "Import from · Enter opens");
        let i = p
            .entries
            .iter()
            .position(|e| e.name == "Google Drive (ann@acme.com)")
            .unwrap();
        p.sel = i;
        assert!(p.enter(&acc));
        assert_eq!(p.dir, drive);
        let link = p.entries.iter().find(|e| e.name == "Plan.gdoc").unwrap();
        assert!(!link.accepted && link.note().unwrap().starts_with("link only"));
        p.back(&acc);
        assert!(p.at_sources);
        assert_eq!(p.selected().unwrap().name, "Google Drive (ann@acme.com)");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn counts_online_only_files_before_an_import() {
        let files = vec![
            PathBuf::from("a.pdf"),
            PathBuf::from("b.pdf"),
            PathBuf::from("c.pdf"),
        ];
        let d = download_of(&files, |p| {
            (p != Path::new("a.pdf")).then_some(3 * 1024 * 1024)
        });
        assert_eq!(d.online, [PathBuf::from("b.pdf"), PathBuf::from("c.pdf")]);
        assert_eq!(
            d.question(),
            "2 of 3 files are online only (6 MB). Enter downloads and imports them · x imports only the 1 on this computer · Esc cancels"
        );
        assert!(download_of(&files, |_| None).online.is_empty());
    }

    #[test]
    fn sizes_read_well() {
        assert_eq!(size(10), "1 KB");
        assert_eq!(size(5 * 1024 * 1024), "5 MB");
        assert_eq!(size(3 * 1024 * 1024 * 1024 / 2), "1.5 GB");
    }
}
