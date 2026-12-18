//! The local file picker of the Import view: move with the arrows, → into a folder,
//! ← back up, Space to mark, Enter to import what is marked.
//! On Windows, ← at the top of a drive lists "This PC": your home folder, OneDrive and every drive.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::ingest;

#[derive(Debug, Clone)]
pub struct FsEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub accepted: bool,
}

#[derive(Debug, Default)]
pub struct Picker {
    pub dir: PathBuf,
    pub entries: Vec<FsEntry>,
    pub sel: usize,
    pub marked: BTreeSet<PathBuf>,
    pub error: Option<String>,
}

impl Picker {
    pub fn new(start: PathBuf, accepted: &[String]) -> Self {
        let mut p = Picker {
            dir: start,
            ..Default::default()
        };
        p.load(accepted);
        p
    }

    pub fn load(&mut self, accepted: &[String]) {
        self.error = None;
        self.entries.clear();
        if self.dir.as_os_str().is_empty() {
            self.entries = places();
            self.sel = self.sel.min(self.entries.len().saturating_sub(1));
            return;
        }
        match std::fs::read_dir(&self.dir) {
            Ok(rd) => {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if name.starts_with('.') {
                        continue;
                    }
                    let path = e.path();
                    let is_dir = path.is_dir();
                    let accepted = is_dir || ingest::refuse_type(&path, accepted).is_none();
                    self.entries.push(FsEntry {
                        name,
                        path,
                        is_dir,
                        accepted,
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
                self.sel = 0;
                self.load(accepted);
                true
            }
            _ => false,
        }
    }

    /// Up to the parent folder, keeping the folder we came from highlighted.
    pub fn back(&mut self, accepted: &[String]) {
        let parent = match self.dir.parent() {
            Some(p) => p.to_path_buf(),
            // Above a drive on Windows: "This PC", the list of places.
            None if cfg!(windows) && !self.dir.as_os_str().is_empty() => PathBuf::new(),
            None => return,
        };
        let came_from = std::mem::replace(&mut self.dir, parent);
        self.sel = 0;
        self.load(accepted);
        if let Some(i) = self.entries.iter().position(|e| e.path == came_from) {
            self.sel = i;
        }
    }

    pub fn go(&mut self, dir: PathBuf, accepted: &[String]) {
        self.dir = dir;
        self.sel = 0;
        self.load(accepted);
    }

    /// Marks or unmarks the highlighted file or folder; files of other types cannot be marked.
    pub fn toggle(&mut self) {
        let Some(e) = self.selected().cloned() else {
            return;
        };
        if !e.accepted {
            return;
        }
        if !self.marked.remove(&e.path) {
            self.marked.insert(e.path);
        }
        self.down();
    }

    /// Marks every importable file in this folder (or unmarks them if all are marked).
    pub fn toggle_all(&mut self) {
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

/// The person's home folder: $HOME on macOS and Linux, %USERPROFILE% on Windows.
pub fn home_dir() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf())
}

pub fn home_short(p: &Path) -> String {
    if p.as_os_str().is_empty() {
        return "This PC".into();
    }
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

#[cfg_attr(not(windows), allow(dead_code))]
fn place(name: String, path: PathBuf) -> FsEntry {
    FsEntry {
        name,
        path,
        is_dir: true,
        accepted: true,
    }
}

/// "This PC" on Windows: the home folder, OneDrive if it is set up, and every drive letter.
#[cfg(windows)]
fn places() -> Vec<FsEntry> {
    let mut out = Vec::new();
    if let Some(home) = home_dir() {
        out.push(place("Home".into(), home));
    }
    if let Some(od) = std::env::var_os("OneDrive").map(PathBuf::from) {
        if od.is_dir() {
            out.push(place("OneDrive".into(), od));
        }
    }
    // GetLogicalDrives only reads the drive list: no disk is touched, so an empty
    // card reader or DVD drive neither stalls nor raises a "no disk" dialog.
    // SAFETY: takes no arguments and only returns a bit mask.
    let mask = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() };
    for (i, letter) in ('A'..='Z').enumerate() {
        if mask & (1 << i) != 0 {
            out.push(place(
                format!("{letter}:"),
                PathBuf::from(format!("{letter}:\\")),
            ));
        }
    }
    out
}

#[cfg(not(windows))]
fn places() -> Vec<FsEntry> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_and_navigates() {
        let dir = std::env::temp_dir().join(format!("hippo-picker-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.pdf"), "x").unwrap();
        std::fs::write(dir.join("b.exe"), "x").unwrap();
        std::fs::write(dir.join("sub/c.md"), "x").unwrap();
        let acc = vec!["pdf".to_string(), "md".to_string()];
        let mut p = Picker::new(dir.clone(), &acc);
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
    fn this_pc_lists_home_and_drives() {
        let acc = vec!["pdf".to_string()];
        let mut p = Picker::new(PathBuf::from("C:\\"), &acc);
        p.back(&acc);
        assert!(p.dir.as_os_str().is_empty());
        assert_eq!(home_short(&p.dir), "This PC");
        assert!(p.entries.iter().any(|e| e.name == "Home"));
        // The drive we came from stays highlighted, and → goes back into it.
        assert_eq!(p.selected().unwrap().name, "C:");
        assert!(p.enter(&acc));
        assert_eq!(p.dir, PathBuf::from("C:\\"));
    }

    #[cfg(not(windows))]
    #[test]
    fn root_stays_put_off_windows() {
        let acc = vec!["pdf".to_string()];
        let mut p = Picker::new(PathBuf::from("/"), &acc);
        p.back(&acc);
        assert_eq!(p.dir, PathBuf::from("/"));
    }
}
