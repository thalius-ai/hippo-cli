//! Looking before importing: `hippo ingest --dry-run` and `hippo places`.
//! Both read metadata only: no file is opened or read, so no cloud app downloads
//! anything, nothing is sent to Hippocampus and no credits are used.

use std::path::{Path, PathBuf};

use hippo_core::clouds::{self, CloudFolder};
use serde_json::{Value, json};

use crate::ingest;
use crate::output::*;

/// The types Hippocampus takes today (README, "Import files"). A real import asks
/// Hippocampus for its list; the dry run stays offline and uses this one.
const USUAL_TYPES: [&str; 6] = ["pdf", "docx", "pptx", "xlsx", "md", "txt"];
/// How many files of each kind the dry run names.
const SHOW: usize = 10;

/// What an import would do with one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// On this computer: imported.
    Import,
    /// Online only and --download given: the cloud app downloads it, then it is imported.
    Download,
    /// Online only: left out.
    OnlineOnly,
    /// A Google Docs link file: holds an address, not the document.
    LinkOnly,
    /// A type Hippocampus does not take.
    OtherType,
    /// An editor's owner or lock file, a temporary or a system file: never imported.
    TempOrSystem,
}

impl Verdict {
    const ALL: [Verdict; 6] = [
        Verdict::Import,
        Verdict::Download,
        Verdict::OnlineOnly,
        Verdict::LinkOnly,
        Verdict::OtherType,
        Verdict::TempOrSystem,
    ];

    fn key(self) -> &'static str {
        match self {
            Verdict::Import => "import",
            Verdict::Download => "download_and_import",
            Verdict::OnlineOnly => "online_only_left_out",
            Verdict::LinkOnly => "link_only",
            Verdict::OtherType => "type_not_taken",
            Verdict::TempOrSystem => "temporary_or_system",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Verdict::Import => "on this computer, imported",
            Verdict::Download => "online only, downloaded first",
            Verdict::OnlineOnly => "online only, left out",
            Verdict::LinkOnly => "Google Docs link, left out",
            Verdict::OtherType => "other type, left out",
            Verdict::TempOrSystem => "temporary or system file, left out",
        }
    }
}

pub fn verdict(path: &Path, online_only: bool, download: bool, accepted: &[String]) -> Verdict {
    if ingest::temp_or_system(path) {
        Verdict::TempOrSystem
    } else if clouds::link_file(path) {
        Verdict::LinkOnly
    } else if ingest::refuse_type(path, accepted).is_some() {
        Verdict::OtherType
    } else if online_only && download {
        Verdict::Download
    } else if online_only {
        Verdict::OnlineOnly
    } else {
        Verdict::Import
    }
}

/// `hippo ingest --dry-run`: what an import would do, file by file. Imports nothing.
pub fn dry_run(
    paths: &[PathBuf],
    recursive: bool,
    download: bool,
    json: bool,
) -> anyhow::Result<()> {
    let accepted: Vec<String> = USUAL_TYPES.iter().map(|t| t.to_string()).collect();
    let rows: Vec<(PathBuf, Verdict, u64)> = ingest::collect(paths, recursive, None, true)?
        .into_iter()
        .map(|f| {
            let peek = clouds::peek(&f);
            let online = peek.is_some_and(|p| p.online_only);
            let v = verdict(&f, online, download, &accepted);
            (f, v, peek.map_or(0, |p| p.len))
        })
        .collect();
    let of = |v: Verdict| rows.iter().filter(move |(_, r, _)| *r == v);

    if json {
        let files: Vec<Value> = rows
            .iter()
            .map(|(f, v, len)| json!({ "file": f.display().to_string(), "state": v.key(), "bytes": len }))
            .collect();
        print_json(&json!({ "dry_run": true, "download": download, "files": files }));
        return Ok(());
    }

    println!("Dry run: nothing is imported or downloaded, and no credits are used.");
    println!(
        "{} file(s) in {}",
        rows.len(),
        paths
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    );
    for v in Verdict::ALL {
        let n = of(v).count();
        if n == 0 && v == Verdict::Download {
            continue;
        }
        let bytes: u64 = of(v).map(|(_, _, b)| b).sum();
        println!("  {:<36} {n:>6}  {}", v.label(), size(bytes));
    }
    for v in Verdict::ALL {
        let n = of(v).count();
        if n == 0 {
            continue;
        }
        println!("\n{} ({n}):", v.label());
        for (f, _, len) in of(v).take(SHOW) {
            println!("  {}  {}", short(f, paths), size(*len));
        }
        if n > SHOW {
            println!("  … and {} more", n - SHOW);
        }
    }
    println!();
    if of(Verdict::OnlineOnly).next().is_some() {
        println!(
            "Add --download to have the cloud app download the online-only files and import them."
        );
    }
    if of(Verdict::LinkOnly).next().is_some() {
        println!(
            "Google Docs, Sheets and Slides: download them as PDF or Word in Google Drive first."
        );
    }
    let taken = of(Verdict::Import).count() + of(Verdict::Download).count();
    if taken > ingest::MAX_FILES {
        println!(
            "A real import takes at most {} files at a time.",
            ingest::MAX_FILES
        );
    }
    println!(
        "Types checked against the usual list ({}); a real import asks Hippocampus.",
        USUAL_TYPES.join(", ")
    );
    Ok(())
}

/// Files under a folder, counted from metadata only.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Count {
    pub local: usize,
    pub online: usize,
    pub online_bytes: u64,
    pub links: usize,
    /// True when the count stopped at the limit.
    pub more: bool,
}

/// Counts the files under `dir` up to `limit`: hidden folders, temporary and system
/// files are skipped, links are not followed.
pub fn count(dir: &Path, limit: usize, online_size: impl Fn(&Path) -> Option<u64>) -> Count {
    let mut c = Count::default();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                if !e.file_name().to_string_lossy().starts_with('.') {
                    stack.push(e.path());
                }
                continue;
            }
            if !ft.is_file() || ingest::temp_or_system(&e.path()) {
                continue;
            }
            if c.local + c.online + c.links >= limit {
                c.more = true;
                return c;
            }
            let path = e.path();
            if clouds::link_file(&path) {
                c.links += 1;
            } else if let Some(bytes) = online_size(&path) {
                c.online += 1;
                c.online_bytes += bytes;
            } else {
                c.local += 1;
            }
        }
    }
    c
}

/// `hippo places`: the cloud drives hippo finds, and with `counts` how many of their
/// files are on this computer and how many are online only.
pub fn places(counts: bool, json: bool) -> anyhow::Result<()> {
    const LIMIT: usize = 100_000;
    let found: Vec<CloudFolder> = clouds::discover();
    let home = directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf());
    let rows: Vec<(CloudFolder, Option<Count>)> = found
        .into_iter()
        .map(|c| {
            let n = counts.then(|| count(&c.path, LIMIT, clouds::online_size));
            (c, n)
        })
        .collect();

    if json {
        let items: Vec<Value> = rows
            .iter()
            .map(|(c, n)| {
                let mut v = json!({ "service": c.service, "account": c.account, "path": c.path.display().to_string() });
                if let Some(n) = n {
                    v["files"] = json!({
                        "on_this_computer": n.local,
                        "online_only": n.online,
                        "online_only_bytes": n.online_bytes,
                        "link_only": n.links,
                        "stopped_at_limit": n.more,
                    });
                }
                v
            })
            .collect();
        let home = home.map(|h| h.display().to_string());
        print_json(&json!({ "home": home, "clouds": items }));
        return Ok(());
    }

    if let Some(h) = &home {
        println!("Home folder: {}", h.display());
    }
    if rows.is_empty() {
        println!(
            "No Google Drive, OneDrive, Dropbox, iCloud Drive or Box folder found on this computer."
        );
        return Ok(());
    }
    println!("Cloud drives:");
    for (c, n) in &rows {
        println!("  {}", c.label());
        println!("    {}", c.path.display());
        if let Some(n) = n {
            println!(
                "    {}{} files on this computer · {} online only ({}) · {} Google Docs links",
                n.local,
                if n.more { "+" } else { "" },
                n.online,
                size(n.online_bytes),
                n.links
            );
            if n.more {
                println!("    (stopped counting at {LIMIT} files)");
            }
        }
    }
    Ok(())
}

fn size(bytes: u64) -> String {
    if bytes == 0 {
        "0 KB".into()
    } else {
        crate::tui::files::size(bytes)
    }
}

/// The path under the folder given on the command line, else in full.
fn short(path: &Path, roots: &[PathBuf]) -> String {
    roots
        .iter()
        .find_map(|r| {
            path.strip_prefix(r)
                .ok()
                .filter(|p| !p.as_os_str().is_empty())
        })
        .map_or_else(|| path.display().to_string(), |p| p.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdicts() {
        let acc = vec!["pdf".to_string()];
        assert_eq!(
            verdict(Path::new("a.pdf"), false, false, &acc),
            Verdict::Import
        );
        assert_eq!(
            verdict(Path::new("a.pdf"), true, false, &acc),
            Verdict::OnlineOnly
        );
        assert_eq!(
            verdict(Path::new("a.pdf"), true, true, &acc),
            Verdict::Download
        );
        assert_eq!(
            verdict(Path::new("a.gdoc"), false, false, &acc),
            Verdict::LinkOnly
        );
        assert_eq!(
            verdict(Path::new("a.exe"), true, false, &acc),
            Verdict::OtherType
        );
        for temp in [
            "~$a.pdf",
            "~WRL0001.tmp",
            ".DS_Store",
            "._a.pdf",
            "Thumbs.db",
        ] {
            assert_eq!(
                verdict(Path::new(temp), false, true, &acc),
                Verdict::TempOrSystem,
                "{temp}"
            );
        }
    }

    #[test]
    fn counts_local_online_and_link_files() {
        let dir = std::env::temp_dir().join(format!("hippo-count-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        for f in [
            "a.pdf",
            "b.pdf",
            "sub/c.pdf",
            "sub/Plan.gdoc",
            ".hidden",
            "~$a.pdf",
            "sub/desktop.ini",
        ] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        // b.pdf stands in for an online-only file of 2 MB.
        let online = |p: &Path| (p.file_name().unwrap() == "b.pdf").then_some(2 * 1024 * 1024);
        let c = count(&dir, 100, online);
        assert_eq!(
            c,
            Count {
                local: 2,
                online: 1,
                online_bytes: 2 * 1024 * 1024,
                links: 1,
                more: false
            }
        );
        assert!(count(&dir, 2, online).more);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
