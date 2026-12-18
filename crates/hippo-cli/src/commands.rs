use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, bail};
use hippo_core::api::{AuthSource, SearchRequest};
use hippo_core::store::now;
use hippo_core::{Client, Error};
use indicatif::{ProgressBar, ProgressStyle};
use serde_json::{Value, json};

use crate::model;
use crate::output::*;

/// A spinner on stderr, hidden when stderr is not a terminal.
pub fn spinner(msg: &str) -> ProgressBar {
    if !std::io::stderr().is_terminal() {
        return ProgressBar::hidden();
    }
    let pb = ProgressBar::new_spinner();
    pb.set_style(ProgressStyle::with_template("{spinner:.magenta} {msg}").expect("valid template"));
    pb.set_message(msg.to_string());
    pb.enable_steady_tick(Duration::from_millis(90));
    pb
}

/// A link the terminal can open with a click (OSC 8 where supported; the plain
/// address is printed either way).
fn terminal_link(url: &str) -> String {
    if std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none() {
        format!("\x1b]8;;{url}\x1b\\{url}\x1b]8;;\x1b\\")
    } else {
        url.to_string()
    }
}

fn can_open_browser() -> bool {
    if std::env::var_os("SSH_CONNECTION").is_some() || std::env::var_os("SSH_TTY").is_some() {
        return false;
    }
    if cfg!(target_os = "linux") {
        return std::env::var_os("DISPLAY").is_some()
            || std::env::var_os("WAYLAND_DISPLAY").is_some();
    }
    true
}

pub async fn login(client: &Client, no_browser: bool, json_out: bool) -> anyhow::Result<()> {
    if Client::auth_source() != AuthSource::Login {
        eprintln!(
            "{}",
            err_dim(
                "Note: HIPPO_TOKEN or HIPPO_CLIENT_ID is set; commands use it instead of this sign-in."
            )
        );
    }
    let open = !no_browser && can_open_browser();
    let show = |title: &str, code: &hippo_core::auth::DeviceCode| -> ProgressBar {
        let link = code
            .verification_uri_complete
            .clone()
            .unwrap_or_else(|| code.verification_uri.clone());
        eprintln!("{}", err_bold(title));
        let opened = open && webbrowser::open(&link).is_ok();
        if opened {
            eprintln!("  Your browser is open at the sign-in page. If it is not, open this link:");
        } else {
            eprintln!("  Open this link on any device (a phone works too):");
        }
        // The whole link, with the code in it, alone on its line so terminals make it clickable.
        eprintln!();
        eprintln!("  {}", terminal_link(&link));
        eprintln!();
        eprintln!(
            "  Check that the page shows the code {} and approve.",
            err_bold(&code.user_code)
        );
        eprintln!();
        spinner("Waiting for you to approve…")
    };
    let mut wait: Option<ProgressBar> = None;
    let (_, backend) = client
        .login_device(|code| wait = Some(show("Sign in to Hippocampus", code)))
        .await?;
    if let Some(pb) = wait.take() {
        pb.finish_and_clear();
    }
    let plan = client.entitlement().await.ok().map(|v| model::plan(&v));
    if json_out {
        print_json(
            &json!({ "signed_in": true, "stored_in": backend.to_string(),
            "workspace": plan.as_ref().and_then(|p| p.workspace.clone()),
            "plan": plan.as_ref().and_then(|p| p.plan.clone()) }),
        );
        return Ok(());
    }
    eprintln!("{} Signed in. Saved in the {backend}.", err_ok("✔"));
    if let Some(p) = plan {
        let mut line = Vec::new();
        if let Some(w) = p.workspace {
            line.push(w);
        }
        if let Some(pl) = p.plan {
            line.push(pl);
        }
        if let Some(c) = p.credits {
            line.push(format!("{c} credits"));
        }
        if !line.is_empty() {
            eprintln!("  {}", line.join(" · "));
        }
    }
    eprintln!(
        "{}",
        err_dim("  Next: hippo search \"<question>\"  ·  hippo cli  ·  hippo --help")
    );
    Ok(())
}

pub async fn logout(client: &Client, json_out: bool) -> anyhow::Result<()> {
    let was = client.logout().await?;
    if json_out {
        print_json(&json!({ "signed_out": was }));
    } else if was {
        eprintln!(
            "{} Signed out. This computer's access is revoked.",
            err_ok("✔")
        );
    } else {
        eprintln!("Not signed in.");
    }
    Ok(())
}

pub async fn status(client: &Client, json_out: bool) -> anyhow::Result<()> {
    let s = client.settings();
    let source = Client::auth_source();
    let session = client.stored_session().await?;
    let signed_in = source != AuthSource::Login || session.is_some();
    let ent = if signed_in {
        Some(client.entitlement().await)
    } else {
        None
    };
    if json_out {
        print_json(&json!({
            "api": s.api_url.as_str(), "profile": s.profile, "signed_in": signed_in,
            "auth": match source { AuthSource::EnvToken => "HIPPO_TOKEN", AuthSource::ApiClient => "api_client", AuthSource::Login => "login" },
            "entitlement": ent.as_ref().and_then(|r| r.as_ref().ok()),
        }));
        return Ok(());
    }
    println!("{}  {}", dim("API     "), s.api_url);
    println!("{}  {}", dim("Profile "), s.profile);
    let how = match source {
        AuthSource::EnvToken => "access token from HIPPO_TOKEN".to_string(),
        AuthSource::ApiClient => "API client from HIPPO_CLIENT_ID".to_string(),
        AuthSource::Login => match &session {
            Some(t) if t.refresh_token.is_some() => "signed in (renews by itself)".to_string(),
            Some(t) => format!(
                "signed in, token valid {} more min",
                t.expires_at.saturating_sub(now()) / 60
            ),
            None => "not signed in · run hippo login".to_string(),
        },
    };
    println!("{}  {}", dim("Sign-in "), how);
    match ent {
        Some(Ok(v)) => {
            let p = model::plan(&v);
            if let Some(w) = p.workspace {
                println!("{}  {}", dim("Workspace"), w);
            }
            if let Some(pl) = p.plan {
                println!("{}  {}", dim("Plan    "), pl);
            }
            if let Some(c) = p.credits {
                println!("{}  {}", dim("Credits "), c);
            }
        }
        Some(Err(e)) => return Err(e.into()),
        None => {}
    }
    Ok(())
}

pub async fn credits(client: &Client, json_out: bool) -> anyhow::Result<()> {
    let v = client.entitlement().await?;
    if json_out {
        print_json(&v);
        return Ok(());
    }
    let p = model::plan(&v);
    let m = v.get("meter").cloned().unwrap_or(Value::Null);
    let pr = v.get("pricing").cloned().unwrap_or(Value::Null);
    let row = |label: &str, value: Option<String>| {
        if let Some(val) = value {
            println!("{}  {}", dim(&format!("{label:<15}")), val);
        }
    };
    row("Plan", p.plan);
    row("Credits left", p.credits.map(|c| bold(&c)));
    let num = |v: &Value, k: &str| v.get(k).and_then(Value::as_i64).map(model::thousands);
    row(
        "Used",
        num(&m, "spent").map(|s| {
            format!(
                "{s} this period ({}% of {})",
                text(&m, &["percent_used"]).unwrap_or_default(),
                num(&m, "total_granted").unwrap_or_default()
            )
        }),
    );
    row("Renews", text(&m, &["renews_at"]));
    let pages = match (
        num(&v, "corpus_pages_used"),
        v.get("limits").and_then(|l| num(l, "corpus_pages")),
    ) {
        (Some(u), Some(l)) => Some(format!("{u} of {l}")),
        (Some(u), None) => Some(u),
        _ => None,
    };
    row("Pages stored", pages);
    let prices: Vec<String> = [
        ("search_coins", "search"),
        ("question_coins", "question"),
        ("page_coins", "page imported"),
    ]
    .iter()
    .filter_map(|(k, l)| text(&pr, &[k]).map(|n| format!("{n} per {l}")))
    .collect();
    if !prices.is_empty() {
        row("Prices", Some(prices.join(" · ")));
    }
    let types = model::accepted_types(&v);
    if !types.is_empty() {
        row("Import types", Some(types.join(", ")));
    }
    Ok(())
}

pub async fn ls(client: &Client, folder: Option<&str>, json_out: bool) -> anyhow::Result<()> {
    if let Some(name) = folder {
        let pb = spinner("Reading the folder summary…");
        let v = client.folder_summary(name).await;
        pb.finish_and_clear();
        let v = v?;
        if json_out {
            print_json(&v);
        } else {
            println!("{}", bold(name));
            println!("{}", model::folder_summary(&v));
        }
        return Ok(());
    }
    let v = client.folders().await?;
    if json_out {
        print_json(&v);
        return Ok(());
    }
    let list = model::folders(&v);
    if list.is_empty() {
        println!("No folders yet. Import files with: hippo ingest <files> --folder <name>");
        return Ok(());
    }
    let has_count = list.iter().any(|f| f.documents.is_some());
    let has_detail = list.iter().any(|f| f.detail.is_some());
    let mut head = vec!["Folder"];
    if has_count {
        head.push("Documents");
    }
    if has_detail {
        head.push("Details");
    }
    let mut t = table(&head);
    for f in &list {
        let mut row = vec![f.name.clone()];
        if has_count {
            row.push(f.documents.clone().unwrap_or_default());
        }
        if has_detail {
            row.push(f.detail.as_deref().map(|d| clip(d, 60)).unwrap_or_default());
        }
        t.add_row(row);
    }
    if has_count {
        if let Some(c) = t.column_mut(1) {
            c.set_cell_alignment(comfy_table::CellAlignment::Right);
        }
    }
    println!("{t}");
    println!(
        "{}",
        dim(&format!(
            "{} folders · summary: hippo ls <folder>",
            list.len()
        ))
    );
    Ok(())
}

pub async fn search(
    client: &Client,
    req: &SearchRequest,
    long: bool,
    json_out: bool,
) -> anyhow::Result<()> {
    let pb = spinner(&match &req.folder_name {
        Some(f) => format!("Searching {f}…"),
        None => "Searching…".to_string(),
    });
    let v = client.search(req).await;
    pb.finish_and_clear();
    let v = v?;
    if json_out {
        print_json(&v);
        return Ok(());
    }
    let hits = model::hits(&v);
    if hits.is_empty() {
        if v.as_object().is_some_and(|o| !o.is_empty()) && !looks_empty(&v) {
            print_json(&v);
        } else {
            println!("Nothing found. Try other words, or drop --folder / --tag.");
        }
        return Ok(());
    }
    let width = terminal_width().saturating_sub(5).clamp(40, 110);
    for (i, h) in hits.iter().enumerate() {
        println!("{} {}", accent(&format!("[S{}]", i + 1)), bold(&h.title));
        let place = h.place();
        if !place.is_empty() {
            println!("     {}", dim(&place));
        }
        let body = if long {
            h.text.split_whitespace().collect::<Vec<_>>().join(" ")
        } else {
            clip(&h.text, width * 3)
        };
        for line in wrap(&body, width) {
            println!("     {line}");
        }
        if let Some(l) = &h.link {
            println!("     {}", dim(l));
        }
        println!();
    }
    let docs: std::collections::BTreeSet<_> = hits.iter().map(|h| h.title.as_str()).collect();
    let plural =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    println!(
        "{}",
        dim(&format!(
            "{} from {}",
            plural(hits.len(), "extract", "extracts"),
            plural(docs.len(), "document", "documents")
        ))
    );
    Ok(())
}

fn looks_empty(v: &Value) -> bool {
    v.as_object().is_some_and(|o| {
        o.values().all(|x| {
            matches!(x, Value::Array(a) if a.is_empty())
                || x.is_null()
                || x.is_number()
                || x.is_string()
        })
    })
}

pub fn terminal_width() -> usize {
    ratatui::crossterm::terminal::size()
        .map(|(w, _)| w as usize)
        .unwrap_or(100)
}

pub fn wrap(s: &str, width: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for w in s.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + w.chars().count() > width {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(w);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

pub async fn job(client: &Client, id: &str, json_out: bool) -> anyhow::Result<()> {
    let v = client.job(id).await?;
    if json_out {
        print_json(&v)
    } else {
        print_fields(&v)
    }
    Ok(())
}

pub async fn info(client: &Client, id: &str, json_out: bool) -> anyhow::Result<()> {
    let v = client.document_metadata(id).await?;
    if json_out {
        print_json(&v)
    } else {
        print_fields(&v)
    }
    Ok(())
}

pub async fn pdf(
    client: &Client,
    id: &str,
    output: Option<PathBuf>,
    force: bool,
    json_out: bool,
) -> anyhow::Result<()> {
    let to_stdout = output.as_deref().is_some_and(|p| p.as_os_str() == "-");
    if to_stdout && std::io::stdout().is_terminal() {
        bail!("Not writing a PDF to the terminal; pipe it or use --output <file>.");
    }
    let path = match output {
        Some(p) if !to_stdout => p,
        Some(_) => PathBuf::new(),
        None => {
            let title = client
                .document_metadata(id)
                .await
                .ok()
                .and_then(|m| text(&m, &["title", "filename", "name"]));
            PathBuf::from(safe_filename(title.as_deref().unwrap_or(id)))
        }
    };
    if !to_stdout && path.exists() && !force {
        bail!(
            "{} exists. Use --force to replace it, or --output <file>.",
            path.display()
        );
    }
    let pb = spinner("Downloading…");
    let bytes = client.document_pdf(id).await;
    pb.finish_and_clear();
    let bytes = match bytes {
        Err(Error::NotFound(_)) => bail!(Error::NotFound(
            "no original PDF for this document (text and Markdown imports keep none), or no access to it.".into()
        )),
        other => other?,
    };
    if to_stdout {
        std::io::stdout().write_all(&bytes)?;
        return Ok(());
    }
    std::fs::write(&path, &bytes).with_context(|| format!("could not write {}", path.display()))?;
    if json_out {
        print_json(&json!({ "saved": path.display().to_string(), "bytes": bytes.len() }));
    } else {
        eprintln!(
            "{} Saved {} ({} KB)",
            err_ok("✔"),
            path.display(),
            bytes.len().div_ceil(1024)
        );
    }
    Ok(())
}

/// A file name from a document title: no path separators or control characters, ends in .pdf.
pub fn safe_filename(title: &str) -> String {
    let stem = title.trim_end_matches(".pdf").trim_end_matches(".PDF");
    let mut name: String = stem
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect::<String>()
        .trim_matches(|c| c == '.' || c == ' ')
        .chars()
        .take(120)
        .collect();
    if name.is_empty() {
        name = "document".into();
    }
    if windows_device_name(&name) {
        name.insert(0, '_');
    }
    format!("{name}.pdf")
}

/// CON, NUL, COM1… are devices on Windows, even with an extension: "NUL.pdf" saves nothing.
fn windows_device_name(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or("").trim_end();
    let upper = base.to_ascii_uppercase();
    matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.len() == 4
            && upper.as_bytes()[3].is_ascii_digit()
            && upper.as_bytes()[3] != b'0')
}

pub async fn api(
    client: &Client,
    method: &str,
    path: &str,
    data: Option<&str>,
) -> anyhow::Result<()> {
    let body = match data {
        Some(d) => Some(
            serde_json::from_str::<Value>(d)
                .map_err(|e| Error::InvalidInput(format!("--data is not JSON: {e}")))?,
        ),
        None => None,
    };
    let m = if method.eq_ignore_ascii_case("post") {
        reqwest::Method::POST
    } else {
        reqwest::Method::GET
    };
    let v = client.raw(m, path, body).await?;
    print_json(&v);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filenames_are_safe() {
        assert_eq!(safe_filename("../../etc/passwd"), "_.._etc_passwd.pdf");
        assert_eq!(safe_filename("Lease: HQ.pdf"), "Lease_ HQ.pdf");
        assert_eq!(safe_filename(""), "document.pdf");
        assert_eq!(safe_filename("con"), "_con.pdf");
        assert_eq!(safe_filename("NUL.notes"), "_NUL.notes.pdf");
        assert_eq!(safe_filename("COM1"), "_COM1.pdf");
        assert_eq!(safe_filename("COM10"), "COM10.pdf");
        assert_eq!(safe_filename("Console"), "Console.pdf");
    }

    #[test]
    fn wraps_words() {
        assert_eq!(wrap("aa bb cc", 5), vec!["aa bb", "cc"]);
    }
}
