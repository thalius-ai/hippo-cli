//! Printing: colours that switch off when piped or with NO_COLOR, tables,
//! and readers that pull fields out of API answers by their likely names.

use comfy_table::{ContentArrangement, Table, presets::UTF8_FULL_CONDENSED};
use owo_colors::{OwoColorize, Stream};
use serde_json::Value;

pub fn accent(s: &str) -> String {
    s.if_supports_color(Stream::Stdout, |t| t.magenta())
        .to_string()
}
pub fn bold(s: &str) -> String {
    s.if_supports_color(Stream::Stdout, |t| t.bold())
        .to_string()
}
pub fn dim(s: &str) -> String {
    s.if_supports_color(Stream::Stdout, |t| t.dimmed())
        .to_string()
}
pub fn ok(s: &str) -> String {
    s.if_supports_color(Stream::Stdout, |t| t.green())
        .to_string()
}
pub fn err_accent(s: &str) -> String {
    s.if_supports_color(Stream::Stderr, |t| t.red()).to_string()
}
pub fn err_ok(s: &str) -> String {
    s.if_supports_color(Stream::Stderr, |t| t.green())
        .to_string()
}
pub fn err_dim(s: &str) -> String {
    s.if_supports_color(Stream::Stderr, |t| t.dimmed())
        .to_string()
}
pub fn err_bold(s: &str) -> String {
    s.if_supports_color(Stream::Stderr, |t| t.bold())
        .to_string()
}

pub fn print_json(v: &Value) {
    println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
}

pub fn table(header: &[&str]) -> Table {
    let mut t = Table::new();
    t.load_preset(UTF8_FULL_CONDENSED)
        .apply_modifier(comfy_table::modifiers::UTF8_ROUND_CORNERS)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_header(
            header
                .iter()
                .map(|h| comfy_table::Cell::new(h).add_attribute(comfy_table::Attribute::Bold)),
        );
    if !std::io::IsTerminal::is_terminal(&std::io::stdout())
        || std::env::var_os("NO_COLOR").is_some()
    {
        t.force_no_tty();
    }
    t
}

// ---------- reading fields ----------

/// The first present, non-null field among `keys`.
pub fn pick<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().find_map(|k| v.get(*k).filter(|x| !x.is_null()))
}

/// A field as text (strings as they are, numbers and booleans printed).
pub fn text(v: &Value, keys: &[&str]) -> Option<String> {
    pick(v, keys).and_then(scalar)
}

pub fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// The array itself, or the first array found under `keys`.
pub fn list<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a Vec<Value>> {
    if let Value::Array(a) = v {
        return Some(a);
    }
    keys.iter()
        .find_map(|k| v.get(*k).and_then(Value::as_array))
}

/// Prints an object's fields as "label  value" lines, nested objects indented.
pub fn print_fields(v: &Value) {
    fn walk(v: &Value, indent: usize, out: &mut Vec<(String, String)>) {
        if let Value::Object(map) = v {
            for (k, val) in map {
                let label = format!("{}{}", "  ".repeat(indent), human_key(k));
                match val {
                    Value::Object(_) => {
                        out.push((label, String::new()));
                        walk(val, indent + 1, out);
                    }
                    Value::Array(items) if items.is_empty() => out.push((label, "—".into())),
                    Value::Array(items) if items.iter().all(|i| scalar(i).is_some()) => {
                        out.push((
                            label,
                            items
                                .iter()
                                .filter_map(scalar)
                                .collect::<Vec<_>>()
                                .join(", "),
                        ));
                    }
                    Value::Array(items) => out.push((label, format!("{} items", items.len()))),
                    Value::Null => out.push((label, "—".into())),
                    other => out.push((label, scalar(other).unwrap_or_default())),
                }
            }
        }
    }
    let mut rows = Vec::new();
    walk(v, 0, &mut rows);
    let width = rows
        .iter()
        .map(|(k, _)| k.chars().count())
        .max()
        .unwrap_or(0);
    for (k, val) in rows {
        let pad = " ".repeat(width - k.chars().count());
        println!("{}{}  {}", dim(&k), pad, val);
    }
}

pub fn human_key(k: &str) -> String {
    let s = k.replace('_', " ");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => s,
    }
}

/// Collapses whitespace and cuts text to `max` characters on a word boundary.
pub fn clip(s: &str, max: usize) -> String {
    let flat = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    let cut: String = flat.chars().take(max).collect();
    let cut = cut
        .rsplit_once(' ')
        .map(|(a, _)| a.to_string())
        .unwrap_or(cut);
    format!("{cut}…")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pick_skips_null_and_missing() {
        let v = json!({"a": null, "b": "x"});
        assert_eq!(text(&v, &["a", "b"]).as_deref(), Some("x"));
        assert_eq!(text(&v, &["z"]), None);
    }

    #[test]
    fn list_finds_nested_array() {
        let v = json!({"results": [1, 2]});
        assert_eq!(list(&v, &["items", "results"]).unwrap().len(), 2);
        assert_eq!(list(&json!([1]), &[]).unwrap().len(), 1);
    }

    #[test]
    fn clip_cuts_on_words() {
        assert_eq!(clip("one two three", 7), "one…");
        assert_eq!(clip("a\n b", 10), "a b");
    }

    #[test]
    fn human_keys() {
        assert_eq!(human_key("credits_left"), "Credits left");
    }
}
