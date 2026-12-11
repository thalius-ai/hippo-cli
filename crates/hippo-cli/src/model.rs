//! Typed views of API answers, shared by the plain commands and `hippo cli`.

use serde_json::Value;

use crate::output::{list, pick, text};

#[derive(Debug, Clone, Default)]
pub struct Hit {
    pub title: String,
    pub folder: Option<String>,
    pub section: Option<String>,
    pub page: Option<String>,
    pub text: String,
    pub link: Option<String>,
}

impl Hit {
    pub fn place(&self) -> String {
        let mut parts = Vec::new();
        if let Some(f) = &self.folder {
            parts.push(f.clone());
        }
        if let Some(s) = self.section.as_ref().filter(|s| **s != self.title) {
            parts.push(s.clone());
        }
        if let Some(p) = &self.page {
            parts.push(format!("p. {p}"));
        }
        parts.join(" · ")
    }
}

const HIT_LISTS: &[&str] = &[
    "sources",
    "results",
    "extracts",
    "matches",
    "hits",
    "documents",
    "items",
    "data",
];

pub fn hits(v: &Value) -> Vec<Hit> {
    let Some(items) = list(v, HIT_LISTS) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        let doc = pick(item, &["document", "doc", "source"]).unwrap_or(&Value::Null);
        let title = text(
            item,
            &["document_title", "title", "doc_title", "filename", "name"],
        )
        .or_else(|| text(doc, &["title", "filename", "name"]))
        .unwrap_or_else(|| "Untitled document".into());
        let base = Hit {
            title,
            folder: text(item, &["folder", "folder_name", "folder_title"])
                .or_else(|| text(doc, &["folder", "folder_name"])),
            section: text(
                item,
                &[
                    "leaf_title",
                    "section",
                    "heading",
                    "section_title",
                    "chapter",
                ],
            )
            .or_else(|| {
                list(item, &["heading_path"])
                    .and_then(|h| h.last())
                    .and_then(crate::output::scalar)
            })
            .map(|s| clean_heading(&s)),
            page: page_range(item),
            text: String::new(),
            link: text(item, &["link", "url", "deep_link"]),
        };
        // Some answers group extracts under each document.
        if let Some(extracts) = list(item, &["extracts", "chunks", "passages", "matches"]) {
            for e in extracts {
                let mut h = base.clone();
                h.text = text(e, &["text", "extract", "content", "snippet"])
                    .or_else(|| e.as_str().map(String::from))
                    .unwrap_or_default();
                h.section = text(e, &["section", "heading"]).or(h.section);
                h.page = text(e, &["page", "page_number", "pages"]).or(h.page);
                h.link = text(e, &["link", "url"]).or(h.link);
                out.push(h);
            }
        } else {
            let mut h = base;
            let raw = text(
                item,
                &[
                    "text", "extract", "content", "snippet", "excerpt", "summary",
                ],
            )
            .unwrap_or_default();
            h.text = strip_leading_heading(&raw);
            out.push(h);
        }
    }
    out
}

#[derive(Debug, Clone, Default)]
pub struct Folder {
    pub name: String,
    pub documents: Option<String>,
    pub detail: Option<String>,
}

pub fn folders(v: &Value) -> Vec<Folder> {
    let Some(items) = list(v, &["folders", "items", "data", "results"]) else {
        return Vec::new();
    };
    items
        .iter()
        .map(|f| match f {
            Value::String(s) => Folder {
                name: s.clone(),
                ..Default::default()
            },
            _ => Folder {
                name: text(f, &["name", "folder_name", "title"])
                    .unwrap_or_else(|| "(no name)".into()),
                documents: text(
                    f,
                    &["document_count", "documents", "count", "docs", "file_count"],
                ),
                detail: text(f, &["description", "summary", "access", "role"]),
            },
        })
        .collect()
}

/// A folder's summary as plain text, then the questions it answers.
pub fn folder_summary(v: &Value) -> String {
    let fs = pick(v, &["folder_summary"]).unwrap_or(v);
    let mut out = text(fs, &["content", "summary", "text", "description"])
        .map(|c| {
            c.lines()
                .filter(|l| !l.starts_with("# "))
                .collect::<Vec<_>>()
                .join("\n")
                .trim()
                .to_string()
        })
        .unwrap_or_default();
    if let Some(qs) = list(fs, &["questions"]).filter(|q| !q.is_empty()) {
        out.push_str("\n\nQuestions it answers:\n");
        for q in qs.iter().filter_map(crate::output::scalar) {
            out.push_str(&format!("  • {q}\n"));
        }
    }
    if out.is_empty() {
        "No summary yet.".into()
    } else {
        out.trim_end().to_string()
    }
}

fn page_range(item: &Value) -> Option<String> {
    let start = text(item, &["start_page", "page", "page_number", "page_start"]);
    let end = text(item, &["end_page", "page_end"]);
    match (start, end) {
        (Some(s), Some(e)) if s != e => Some(format!("{s}–{e}")),
        (Some(s), _) => Some(s),
        (None, e) => e,
    }
}

/// Headings come with Markdown marks and sometimes an emoji and number in front.
fn clean_heading(h: &str) -> String {
    h.trim_start_matches('#').trim().to_string()
}

/// Extracts start with their own heading line; the heading is shown separately.
fn strip_leading_heading(t: &str) -> String {
    let t = t.trim_start();
    if t.starts_with('#') {
        t.split_once('\n')
            .map(|(_, rest)| rest.trim_start().to_string())
            .unwrap_or_default()
    } else {
        t.to_string()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub workspace: Option<String>,
    pub plan: Option<String>,
    pub credits: Option<String>,
}

pub fn plan(v: &Value) -> Plan {
    let ws = pick(v, &["workspace", "tenant"]).unwrap_or(&Value::Null);
    Plan {
        workspace: text(ws, &["name", "title", "display_name"])
            .or_else(|| text(v, &["workspace_name", "tenant_name"])),
        plan: text(v, &["package_name", "plan_name", "package", "plan"]),
        credits: credits_left(v).map(thousands),
    }
}

/// Credits left this period: what is left of the plan's included credits plus added credits.
pub fn credits_left(v: &Value) -> Option<i64> {
    let m = pick(v, &["meter"])?;
    let n = |k: &str| m.get(k).and_then(Value::as_i64);
    let included = n("included_granted")? - n("included_consumed").unwrap_or(0);
    Some(included.max(0) + n("added_balance").unwrap_or(0))
}

pub fn thousands(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// File types the workspace accepts for import, lower case, if the API says.
pub fn accepted_types(v: &Value) -> Vec<String> {
    pick(v, &["ingest"])
        .and_then(|i| list(i, &["accepted_types"]))
        .map(|l| {
            l.iter()
                .filter_map(crate::output::scalar)
                .map(|s| s.to_lowercase())
                .collect()
        })
        .unwrap_or_default()
}

/// An import job's state: (finished, failed, label).
pub fn job_state(v: &Value) -> (bool, bool, String) {
    if let Some(done) = v.get("done").and_then(Value::as_bool) {
        let failed_flag = v
            .get("failed")
            .is_some_and(|f| f.as_bool() == Some(true) || f.as_i64().is_some_and(|n| n > 0));
        let results = list(v, &["results"]).cloned().unwrap_or_default();
        let any_failed = results
            .iter()
            .any(|r| r.get("success") == Some(&Value::Bool(false)) && done);
        let label = match (done, text(v, &["progress_percent"])) {
            (false, Some(p)) if p != "0" => format!("processing {p}%"),
            (false, _) => text(v, &["status"]).unwrap_or_else(|| "processing".into()),
            (true, _) => text(v, &["status"]).unwrap_or_else(|| "done".into()),
        };
        return (done, failed_flag || any_failed, label);
    }
    let s = text(v, &["status", "state", "phase"]).unwrap_or_else(|| "working".into());
    let low = s.to_lowercase();
    let failed = ["fail", "error", "reject", "cancel"]
        .iter()
        .any(|w| low.contains(w));
    let done = failed
        || [
            "done", "complete", "succeed", "success", "finish", "ready", "imported",
        ]
        .iter()
        .any(|w| low.contains(w));
    (done, failed, s)
}

pub fn job_id(v: &Value) -> Option<String> {
    text(v, &["job_id", "id", "job"])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn hits_flat_and_grouped() {
        let flat = json!({"results": [{"title": "A", "text": "x", "page": 3}]});
        let h = hits(&flat);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].page.as_deref(), Some("3"));
        let grouped = json!({"documents": [{"document": {"title": "B", "id": "d"}, "extracts": [{"text": "y"}, {"text": "z"}]}]});
        let h = hits(&grouped);
        assert_eq!(h.len(), 2);
        assert_eq!(h[1].title, "B");
    }

    #[test]
    fn real_search_shape() {
        let v = json!({"sources": [{"doc_id": "d1", "document_title": "Bench", "start_page": 1, "end_page": 2,
            "heading_path": ["# A", "B"], "leaf_title": "B", "text": "## B\n\nBody text"}]});
        let h = hits(&v);
        assert_eq!(h[0].title, "Bench");
        assert_eq!(h[0].page.as_deref(), Some("1–2"));
        assert_eq!(h[0].section.as_deref(), Some("B"));
        assert_eq!(h[0].text, "Body text");
    }

    #[test]
    fn real_entitlement_shape() {
        let v = json!({"package_name": "Free", "meter": {"included_granted": 1000, "included_consumed": 64, "added_balance": 2000}});
        let p = plan(&v);
        assert_eq!(p.plan.as_deref(), Some("Free"));
        assert_eq!(p.credits.as_deref(), Some("2,936"));
    }

    #[test]
    fn real_job_shape() {
        let running =
            json!({"done": false, "failed": null, "progress_percent": 40, "status": "processing"});
        assert_eq!(
            job_state(&running),
            (false, false, "processing 40%".to_string())
        );
        let ok = json!({"done": true, "failed": null, "status": "completed", "results": [{"success": true}]});
        assert!(job_state(&ok).0);
        assert!(!job_state(&ok).1);
        let bad = json!({"done": true, "failed": 1, "status": "completed", "results": [{"success": false, "reason": "x"}]});
        assert!(job_state(&bad).1);
    }

    #[test]
    fn folder_summary_with_questions() {
        let v = json!({"folder_summary": {"content": "# T\n\nAbout it.", "questions": ["Q1?"]}});
        let s = folder_summary(&v);
        assert!(s.starts_with("About it."));
        assert!(s.contains("• Q1?"));
    }

    #[test]
    fn job_states() {
        assert!(job_state(&json!({"status": "completed"})).0);
        assert!(!job_state(&json!({"status": "processing"})).0);
        assert!(job_state(&json!({"state": "failed"})).1);
    }

    #[test]
    fn folders_from_strings_or_objects() {
        assert_eq!(folders(&json!(["A", "B"])).len(), 2);
        let f = folders(&json!({"folders": [{"name": "C", "document_count": 4}]}));
        assert_eq!(f[0].documents.as_deref(), Some("4"));
    }
}
