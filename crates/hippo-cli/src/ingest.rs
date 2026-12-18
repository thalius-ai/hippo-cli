//! Importing files: shared by `hippo ingest` and the Import view of `hippo cli`.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use hippo_core::{Client, Error};
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use serde_json::{Value, json};

use crate::model;
use crate::output::*;

const POLL_EVERY: Duration = Duration::from_secs(3);
const GIVE_UP_AFTER: Duration = Duration::from_secs(30 * 60);
pub const MAX_FILES: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    Queued,
    /// The cloud app is fetching an online-only file before it can be uploaded.
    Downloading,
    Uploading,
    Processing(String),
    Done,
    Failed(String),
}

impl Stage {
    pub fn label(&self) -> String {
        match self {
            Stage::Queued => "queued".into(),
            Stage::Downloading => "downloading".into(),
            Stage::Uploading => "uploading".into(),
            Stage::Processing(s) => s.clone(),
            Stage::Done => "imported".into(),
            Stage::Failed(e) => format!("failed: {e}"),
        }
    }
    pub fn finished(&self) -> bool {
        matches!(self, Stage::Done | Stage::Failed(_))
    }
}

/// Expands the given paths into files (folders only with `recursive`). Skips hidden
/// folders, and temporary and system files ([`temp_or_system`]).
pub fn collect_files(paths: &[PathBuf], recursive: bool) -> Result<Vec<PathBuf>, Error> {
    collect(paths, recursive, Some(MAX_FILES), false)
}

/// Like [`collect_files`]; `max` None takes any number of files, and `keep_temp` keeps
/// temporary and system files so that a dry run can show them.
pub fn collect(
    paths: &[PathBuf],
    recursive: bool,
    max: Option<usize>,
    keep_temp: bool,
) -> Result<Vec<PathBuf>, Error> {
    let mut out = Vec::new();
    for p in paths {
        // Metadata only: an online-only file is not downloaded by looking at it.
        let meta = hippo_core::clouds::peek(p)
            .ok_or_else(|| Error::InvalidInput(format!("No such file: {}", p.display())))?;
        if !meta.is_dir {
            if keep_temp || !temp_or_system(p) {
                out.push(p.clone());
            }
        } else {
            if !recursive {
                return Err(Error::InvalidInput(format!(
                    "{} is a folder. Add --recursive to import what is inside.",
                    p.display()
                )));
            }
            walk(p, keep_temp, &mut out)?;
        }
        if max.is_some_and(|m| out.len() > m) {
            return Err(Error::InvalidInput(format!(
                "More than {MAX_FILES} files; import them in smaller batches."
            )));
        }
    }
    if out.is_empty() {
        return Err(Error::InvalidInput("No files to import.".into()));
    }
    Ok(out)
}

fn walk(dir: &Path, keep_temp: bool, out: &mut Vec<PathBuf>) -> Result<(), Error> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let hidden = e.file_name().to_string_lossy().starts_with('.');
        let ft = e.file_type()?;
        if ft.is_dir() {
            if !hidden {
                walk(&e.path(), keep_temp, out)?;
            }
        } else if ft.is_file() && (keep_temp || !temp_or_system(&e.path())) {
            out.push(e.path());
        }
    }
    Ok(())
}

/// Files an editor, the system or a sync app leaves next to documents; never imported:
/// hidden files (`.DS_Store`, AppleDouble `._*`, LibreOffice `.~lock.*`), Office owner
/// files (`~$*`), `~*.tmp` temporary files, `Thumbs.db` and `desktop.ini`.
pub fn temp_or_system(path: &Path) -> bool {
    let Some(name) = path.file_name().map(|n| n.to_string_lossy().to_lowercase()) else {
        return false;
    };
    name.starts_with('.')
        || name.starts_with("~$")
        || (name.starts_with('~') && name.ends_with(".tmp"))
        || name == "thumbs.db"
        || name == "desktop.ini"
}

pub fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".into())
}

/// None when the file's type is accepted (or the list is unknown), else why not.
pub fn refuse_type(path: &Path, accepted: &[String]) -> Option<String> {
    if accepted.is_empty() {
        return None;
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if accepted.contains(&ext) {
        None
    } else {
        Some(format!("type not accepted (use {})", accepted.join(", ")))
    }
}

/// Uploads one file; returns the job id.
pub async fn upload(client: &Client, folder: &str, path: &Path) -> Result<String, Error> {
    let bytes = tokio::fs::read(path).await?;
    if bytes.is_empty() {
        return Err(Error::InvalidInput("the file is empty".into()));
    }
    let v = client.ingest(folder, &file_name(path), bytes).await?;
    model::job_id(&v).ok_or_else(|| Error::Decode("the answer had no job id".into()))
}

/// One poll of a job.
pub async fn check(client: &Client, job_id: &str) -> Stage {
    match client.job(job_id).await {
        Ok(v) => {
            let (done, failed, label) = model::job_state(&v);
            if failed {
                let why = list(&v, &["results"])
                    .and_then(|r| r.iter().find_map(|x| text(x, &["reason", "error"])))
                    .or_else(|| text(&v, &["error", "message", "detail"]))
                    .unwrap_or(label);
                Stage::Failed(why)
            } else if done {
                Stage::Done
            } else {
                Stage::Processing(label)
            }
        }
        Err(Error::RateLimited(_)) | Err(Error::Network(_)) => Stage::Processing("waiting".into()),
        Err(e) => Stage::Failed(e.to_string()),
    }
}

/// Splits files into those to import and the online-only ones left out.
/// With `download` nothing is left out: reading such a file makes the cloud app fetch it.
pub fn leave_out_online(
    files: Vec<PathBuf>,
    download: bool,
    online_only: impl Fn(&Path) -> bool,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    if download {
        return (files, Vec::new());
    }
    files.into_iter().partition(|f| !online_only(f))
}

fn is_online_only(path: &Path) -> bool {
    hippo_core::clouds::online_size(path).is_some()
}

pub struct Options {
    pub recursive: bool,
    pub download: bool,
    pub wait: bool,
    pub json: bool,
}

pub async fn run(
    client: &Client,
    paths: &[PathBuf],
    folder: &str,
    opts: Options,
) -> anyhow::Result<()> {
    let Options {
        recursive,
        download,
        wait,
        json: json_out,
    } = opts;
    let (files, left_out) =
        leave_out_online(collect_files(paths, recursive)?, download, is_online_only);
    if !left_out.is_empty() {
        eprintln!(
            "{} online-only file(s) left out: their content is not on this computer. Add --download to fetch and import them.",
            left_out.len()
        );
    }
    if files.is_empty() {
        return Err(Error::InvalidInput(
            "Nothing imported: every file is online only. Add --download to fetch them first."
                .into(),
        )
        .into());
    }
    let accepted = client
        .entitlement()
        .await
        .map(|v| model::accepted_types(&v))
        .unwrap_or_default();
    let mp = if json_out || !std::io::IsTerminal::is_terminal(&std::io::stderr()) {
        MultiProgress::with_draw_target(indicatif::ProgressDrawTarget::hidden())
    } else {
        MultiProgress::new()
    };
    let style = ProgressStyle::with_template("  {spinner:.magenta} {prefix:<34} {msg}")
        .expect("valid template");
    let width = files
        .iter()
        .map(|f| file_name(f).chars().count())
        .max()
        .unwrap_or(10)
        .min(34);
    let bars: Vec<ProgressBar> = files
        .iter()
        .map(|f| {
            let pb = mp.add(ProgressBar::new_spinner());
            pb.set_style(style.clone());
            pb.set_prefix(clip(&file_name(f), width));
            pb.set_message(dim("queued"));
            pb
        })
        .collect();

    let mut jobs: Vec<(PathBuf, Option<String>, Stage)> = Vec::new();
    for (f, pb) in files.iter().zip(&bars) {
        if let Some(why) = refuse_type(f, &accepted) {
            pb.finish_with_message(err_accent(&format!("skipped: {why}")));
            jobs.push((f.clone(), None, Stage::Failed(why)));
            continue;
        }
        pb.enable_steady_tick(Duration::from_millis(100));
        pb.set_message("uploading");
        match upload(client, folder, f).await {
            Ok(id) => {
                pb.set_message(dim("uploaded, processing"));
                jobs.push((f.clone(), Some(id), Stage::Processing("processing".into())));
            }
            Err(
                e @ (Error::NotSignedIn
                | Error::SessionExpired
                | Error::OutOfCredits(_)
                | Error::Forbidden(_)),
            ) => {
                pb.finish_with_message(err_accent("stopped"));
                mp.clear().ok();
                return Err(e.into());
            }
            Err(e) => {
                pb.finish_with_message(err_accent(&format!("failed: {e}")));
                jobs.push((f.clone(), None, Stage::Failed(e.to_string())));
            }
        }
    }

    if wait {
        let started = Instant::now();
        while jobs.iter().any(|(_, _, s)| !s.finished()) && started.elapsed() < GIVE_UP_AFTER {
            tokio::time::sleep(POLL_EVERY).await;
            for ((_, id, stage), pb) in jobs.iter_mut().zip(&bars) {
                if stage.finished() {
                    continue;
                }
                let Some(id) = id else { continue };
                *stage = check(client, id).await;
                match stage {
                    Stage::Done => pb.finish_with_message(ok("✔ imported")),
                    Stage::Failed(e) => pb.finish_with_message(err_accent(&format!("failed: {e}"))),
                    s => pb.set_message(dim(&s.label())),
                }
            }
        }
    }
    for pb in &bars {
        if !pb.is_finished() {
            pb.finish();
        }
    }

    let done = jobs.iter().filter(|(_, _, s)| *s == Stage::Done).count();
    let failed = jobs
        .iter()
        .filter(|(_, _, s)| matches!(s, Stage::Failed(_)))
        .count();
    if json_out {
        let items: Vec<Value> = jobs
            .iter()
            .map(|(p, id, s)| json!({ "file": p.display().to_string(), "job_id": id, "state": s.label() }))
            .collect();
        let skipped: Vec<String> = left_out.iter().map(|p| p.display().to_string()).collect();
        print_json(&json!({ "folder": folder, "files": items, "online_only_left_out": skipped }));
    } else if wait {
        let msg = format!("{done} of {} imported into {folder}", jobs.len());
        if failed == 0 && done == jobs.len() {
            eprintln!("{} {msg}", err_ok("✔"));
        } else {
            eprintln!("{msg}; {failed} failed (reasons above).");
        }
    } else {
        eprintln!(
            "{} {} uploaded to {folder}. Follow them with: hippo job <id>",
            err_ok("✔"),
            jobs.len()
        );
        for (p, id, _) in &jobs {
            if let Some(id) = id {
                eprintln!("  {}  {}", err_dim(id), file_name(p));
            }
        }
    }
    if failed > 0 {
        anyhow::bail!("{failed} file(s) failed to import");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_need_recursive() {
        let dir = std::env::temp_dir().join(format!("hippo-ingest-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        std::fs::write(dir.join(".hidden"), "h").unwrap();
        std::fs::write(dir.join("sub/b.txt"), "b").unwrap();
        assert!(collect_files(std::slice::from_ref(&dir), false).is_err());
        let files = collect_files(std::slice::from_ref(&dir), true).unwrap();
        assert_eq!(files.len(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn knows_temporary_and_system_files() {
        for name in [
            "~$Budget plan.docx",
            "~$ARTERLY.XLSX",
            ".~lock.Report.odt#",
            "~WRL0001.tmp",
            "~DF1A2B.TMP",
            ".DS_Store",
            "._Report.pdf",
            ".hidden.pdf",
            "Thumbs.db",
            "desktop.ini",
            "Desktop.ini",
        ] {
            assert!(temp_or_system(Path::new(name)), "{name}");
        }
        for name in [
            "Budget plan.docx",
            "~notes.md",
            "report.tmp.pdf",
            "a~$b.docx",
        ] {
            assert!(!temp_or_system(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn temporary_files_are_never_collected_but_a_dry_run_sees_them() {
        let dir = std::env::temp_dir().join(format!("hippo-ingest-temp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        for f in [
            "Plan.docx",
            "~$Plan.docx",
            "sub/Notes.md",
            "sub/~WRL0001.tmp",
            "sub/Thumbs.db",
            ".DS_Store",
            ".git/config.md",
        ] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        let root = std::slice::from_ref(&dir);
        let files = collect_files(root, true).unwrap();
        assert_eq!(files, [dir.join("Plan.docx"), dir.join("sub/Notes.md")]);
        // Named one by one, an owner file is still left out.
        assert!(collect_files(&[dir.join("~$Plan.docx")], false).is_err());
        // The dry run keeps them to show them, but never looks into hidden folders.
        let all = collect(root, true, None, true).unwrap();
        assert_eq!(all.len(), 6);
        assert!(!all.iter().any(|f| f.starts_with(dir.join(".git"))));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn online_only_files_are_left_out_unless_download() {
        let files = vec![PathBuf::from("here.pdf"), PathBuf::from("cloud.pdf")];
        let online = |p: &Path| p == Path::new("cloud.pdf");
        let (keep, out) = leave_out_online(files.clone(), false, online);
        assert_eq!(keep, [PathBuf::from("here.pdf")]);
        assert_eq!(out, [PathBuf::from("cloud.pdf")]);
        let (keep, out) = leave_out_online(files, true, online);
        assert_eq!(keep.len(), 2);
        assert!(out.is_empty());
    }

    #[test]
    fn refuses_unaccepted_types() {
        let acc = vec!["pdf".to_string(), "md".to_string()];
        assert!(refuse_type(Path::new("a.PDF"), &acc).is_none());
        assert!(refuse_type(Path::new("a.exe"), &acc).is_some());
        assert!(refuse_type(Path::new("a.exe"), &[]).is_none());
    }

    #[test]
    fn missing_file_is_input_error() {
        let e = collect_files(&[PathBuf::from("/no/such/file.pdf")], false).unwrap_err();
        assert_eq!(e.exit_code(), 2);
    }
}
