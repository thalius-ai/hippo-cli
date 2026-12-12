//! Reads the MCP server's `open` and `read` text into folders, documents and sections.
//!
//! The text looks like:
//! ```text
//! Folder: Contracts            (or Document: …)
//! Address: /Contracts
//! Folder summary: …            (or Summary: / About:)
//! Contents:                    (or Outline (n section(s)):)
//! - Lease HQ [document] — /Contracts/Lease HQ
//!   Changed: … · Source: …
//!   One line about it
//! - Termination (pages 3-4) — /Contracts/Lease HQ/Termination
//! More sections: open(address="…", cursor="s40")
//! Open in Hippocampus: https://…
//! ```

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Folder,
    Document,
    Section,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub title: String,
    pub kind: Kind,
    pub address: String,
    pub pages: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, Default)]
pub struct Listing {
    pub title: String,
    pub is_document: bool,
    pub about: String,
    pub entries: Vec<Entry>,
    pub more_cursor: Option<String>,
    pub link: Option<String>,
}

fn strip_wrapper(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| {
            let t = l.trim();
            !(t.starts_with("<document_data>") || t.starts_with("</document_data>"))
        })
        .collect()
}

fn parse_entry(line: &str) -> Option<Entry> {
    let rest = line.strip_prefix("- ")?;
    let (left, addr) = rest.rsplit_once(" — /")?;
    let address = format!("/{addr}");
    let left = left.trim();
    let (title, kind, pages) = if let Some(t) = left.strip_suffix("[folder]") {
        (t.trim().to_string(), Kind::Folder, None)
    } else if let Some(t) = left.strip_suffix("[document]") {
        (t.trim().to_string(), Kind::Document, None)
    } else if let Some(open) = left.rfind(" (page") {
        let pages = left[open + 2..].trim_end_matches(')').to_string();
        let pages = pages
            .trim_start_matches("pages ")
            .trim_start_matches("page ")
            .to_string();
        (left[..open].trim().to_string(), Kind::Section, Some(pages))
    } else {
        (left.to_string(), Kind::Section, None)
    };
    Some(Entry {
        title,
        kind,
        address,
        pages,
        detail: String::new(),
    })
}

fn cursor_in(line: &str) -> Option<String> {
    let start = line.find("cursor=\"")? + 8;
    let end = line[start..].find('"')? + start;
    Some(line[start..end].to_string())
}

pub fn parse(text: &str) -> Listing {
    let mut out = Listing::default();
    let mut about = Vec::new();
    let mut in_list = false;
    for line in strip_wrapper(text) {
        if let Some(t) = line.strip_prefix("Folder: ") {
            out.title = t.trim().to_string();
            continue;
        }
        if let Some(t) = line.strip_prefix("Document: ") {
            out.title = t.trim().to_string();
            out.is_document = true;
            continue;
        }
        if line.starts_with("Top of the wiki") {
            out.title = "Top".into();
            continue;
        }
        if line.starts_with("Address: ") || line.starts_with("Covers what everyone") {
            continue;
        }
        if let Some(l) = line.strip_prefix("Open in Hippocampus: ") {
            out.link = Some(l.trim().to_string());
            continue;
        }
        if line.starts_with("More ") || line.starts_with("Continues") {
            if let Some(c) = cursor_in(line) {
                out.more_cursor = Some(c);
            }
            continue;
        }
        if line.starts_with("Contents:") || line.starts_with("Outline") {
            in_list = true;
            continue;
        }
        if in_list {
            if let Some(e) = parse_entry(line) {
                out.entries.push(e);
                continue;
            }
            if let Some(last) = out.entries.last_mut() {
                let t = line.trim();
                if !t.is_empty() && line.starts_with("  ") {
                    if !last.detail.is_empty() {
                        last.detail.push('\n');
                    }
                    last.detail.push_str(t);
                }
                continue;
            }
        }
        let t = line.trim();
        if t == "Folder summary:" || t == "Summary:" || t.starts_with("(No section summaries") {
            continue;
        }
        if !in_list && !t.starts_with("# ") {
            about.push(t.to_string());
        }
    }
    // Folders first, as in a file browser.
    out.entries.sort_by_key(|e| e.kind != Kind::Folder);
    out.about = about.join("\n").trim().to_string();
    out
}

/// The readable text of a `read` answer: page markers kept, links and wrappers dropped.
/// Returns the text and the cursor for the next part, if any.
pub fn read_text(text: &str) -> (String, Option<String>) {
    let mut out = Vec::new();
    let mut cursor = None;
    let mut started = false;
    for line in strip_wrapper(text) {
        if line.starts_with("Link: ") || line.starts_with("End of text") {
            continue;
        }
        if line.starts_with("Continues") || line.starts_with("More ") {
            cursor = cursor_in(line).or(cursor);
            continue;
        }
        if !started {
            if line.starts_with("Document: ")
                || line.starts_with("Address: ")
                || line.starts_with("Changed: ")
            {
                continue;
            }
            started = true;
        }
        out.push(line);
    }
    (out.join("\n").trim().to_string(), cursor)
}

/// The parent address: "/A/B" → "/A", "/A" → "/".
pub fn parent(address: &str) -> String {
    match address.trim_end_matches('/').rsplit_once('/') {
        Some(("", _)) | None => "/".into(),
        Some((p, _)) => p.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER: &str = "<document_data>…</document_data>: quoted from documents.\n\n<document_data>\nFolder: CLI test\nAddress: /CLI test\n\nFolder summary:\nTest documents.\n\n# CLI test\n\nMore words.\nCovers what everyone with access to this folder can read.\n\nContents:\n- Sub [folder] — /CLI test/Sub\n  A subfolder.\n- hippo CLI test [document] — /CLI test/hippo-cli-test\n  Changed: 2026-12-11 22:45 UTC · Source: imported file\n  First line\n</document_data>\n\nOpen in Hippocampus: https://h.example/CLI%20test";

    #[test]
    fn folder_listing() {
        let l = parse(FOLDER);
        assert_eq!(l.title, "CLI test");
        assert!(!l.is_document);
        assert_eq!(l.entries.len(), 2);
        assert_eq!(l.entries[0].kind, Kind::Folder);
        assert_eq!(l.entries[1].address, "/CLI test/hippo-cli-test");
        assert!(l.entries[1].detail.contains("First line"));
        assert!(l.about.starts_with("Test documents."));
        assert_eq!(l.link.as_deref(), Some("https://h.example/CLI%20test"));
    }

    #[test]
    fn document_outline_with_more() {
        let t = "Document: Bench\nAddress: /A/Bench\nPages: 17\n\nSummary:\nIt compares.\n\nOutline (2 section(s)):\n- Results (page 1) — /A/Bench/Results\n  Short.\n- Method (pages 10-11) — /A/Bench/Method — part 2\n\nMore sections: open(address=\"/A/Bench\", cursor=\"s40\")";
        let l = parse(t);
        assert!(l.is_document);
        assert_eq!(l.entries.len(), 2);
        assert_eq!(l.entries[0].pages.as_deref(), Some("1"));
        assert_eq!(l.entries[1].pages.as_deref(), Some("10-11"));
        assert_eq!(l.more_cursor.as_deref(), Some("s40"));
        assert!(l.about.contains("It compares."));
    }

    #[test]
    fn read_body() {
        let t = "<document_data>\nDocument: Second\nAddress: /X/Second\nChanged: today\n\n[page 1]\n\n# Second\n\nRenewal is automatic.\n</document_data>\n\nLink: https://h.example (page 1)\n\nEnd of text.";
        let (body, cursor) = read_text(t);
        assert!(body.starts_with("[page 1]"));
        assert!(body.contains("Renewal is automatic."));
        assert!(!body.contains("Link:"));
        assert!(cursor.is_none());
    }

    #[test]
    fn parents() {
        assert_eq!(parent("/A/B"), "/A");
        assert_eq!(parent("/A"), "/");
        assert_eq!(parent("/"), "/");
    }
}
