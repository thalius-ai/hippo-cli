//! Man pages: `hippo(1)` with examples, environment, files and exit status,
//! plus one page per command (`hippo-search(1)`, …).

use std::io::Write;
use std::path::Path;

use clap_mangen::Man;
use clap_mangen::roff::{Roff, bold, italic, roman};

const MANUAL: &str = "hippo manual";

fn source() -> String {
    format!("hippo {}", env!("CARGO_PKG_VERSION"))
}

/// hippo(1): the generated sections plus the hand-written ones.
pub fn render_main(cmd: clap::Command, w: &mut dyn Write) -> std::io::Result<()> {
    let has_version = cmd.get_version().is_some();
    let man = Man::new(cmd.disable_help_subcommand(true))
        .manual(MANUAL)
        .source(source());
    man.render_title(w)?;
    man.render_name_section(w)?;
    man.render_synopsis_section(w)?;
    man.render_description_section(w)?;
    man.render_options_section(w)?;
    man.render_subcommands_section(w)?;
    extra_sections().to_writer(w)?;
    if has_version {
        man.render_version_section(w)?;
    }
    Ok(())
}

/// Writes hippo.1 and hippo-<command>.1 into `dir`.
pub fn write_all(cmd: clap::Command, dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut built = cmd.clone().disable_help_subcommand(true);
    built.build();
    for sub in built.get_subcommands().filter(|s| !s.is_hide_set()) {
        Man::new(sub.clone())
            .manual(MANUAL)
            .source(source())
            .generate_to(dir)?;
    }
    let mut file = std::fs::File::create(dir.join("hippo.1"))?;
    render_main(cmd, &mut file)
}

fn section(r: &mut Roff, title: &str) {
    r.control("SH", [title]);
}

fn para(r: &mut Roff, text: &str) {
    r.control("PP", []).text([roman(text)]);
}

fn item(r: &mut Roff, term: &str, text: &str) {
    r.control("TP", []).text([bold(term)]).text([roman(text)]);
}

fn example(r: &mut Roff, what: &str, cmd: &str) {
    r.control("PP", []).text([roman(what)]);
    r.control("RS", ["4"])
        .control("nf", [])
        .text([bold(cmd)])
        .control("fi", [])
        .control("RE", []);
}

fn extra_sections() -> Roff {
    let mut r = Roff::new();

    section(&mut r, "GETTING STARTED");
    para(
        &mut r,
        "Run hippo login once. It shows a code and opens the browser; sign in to Hippocampus, check that the code \
         matches and approve. Over SSH or without a browser, open the address on any device, a phone included. \
         The sign-in renews itself until you run hippo logout or remove the connection in Hippocampus under Connect to your AI.",
    );
    para(
        &mut r,
        "hippo cli opens the full-screen app with three views: Search (1), Browse (2) and Import (3). \
         Inside it, Enter runs the search or starts the import, the arrow keys move, i imports into the selected folder, \
         Esc stops typing and q quits.",
    );

    section(&mut r, "EXAMPLES");
    example(
        &mut r,
        "Sign in, then see the plan and credits:",
        "hippo login\nhippo status",
    );
    example(
        &mut r,
        "Choose the AI for answers once, then ask:",
        "hippo setup\nhippo ask \"Which contracts renew automatically?\"",
    );
    example(
        &mut r,
        "Search one folder:",
        "hippo search \"notice period\" --folder Contracts",
    );
    example(
        &mut r,
        "Import a folder of files and wait until they are ready:",
        "hippo ingest ./contracts --recursive --folder Contracts",
    );
    example(
        &mut r,
        "See what an import from a cloud drive would take and leave out (online-only files, Google Docs links), without importing or downloading anything:",
        "hippo ingest ~/Library/CloudStorage/GoogleDrive-*/\"My Drive\" --recursive --dry-run",
    );
    example(
        &mut r,
        "Use the answer in a script:",
        "hippo search \"renewal\" --json | jq -r '.sources[].document_title'",
    );
    example(
        &mut r,
        "Run in CI with an API client:",
        "HIPPO_CLIENT_ID=... HIPPO_CLIENT_SECRET=... hippo ls",
    );
    example(
        &mut r,
        "Install shell completions for zsh:",
        "hippo completions zsh > \"${fpath[1]}/_hippo\"",
    );

    section(&mut r, "CREDITS");
    para(
        &mut r,
        "search uses credits for each search and ingest for each page imported; hippo credits shows the prices and what is left. \
         Every other command is free.",
    );

    section(&mut r, "ENVIRONMENT");
    item(
        &mut r,
        "HIPPO_TOKEN",
        "An access token to use instead of the hippo login sign-in.",
    );
    item(
        &mut r,
        "HIPPO_CLIENT_ID, HIPPO_CLIENT_SECRET",
        "Sign in as an API client created in Hippocampus under Settings, API clients. Meant for CI jobs and servers.",
    );
    item(
        &mut r,
        "HIPPO_PROFILE",
        "The sign-in profile, as --profile. Default: default.",
    );
    item(
        &mut r,
        "HIPPO_API_URL",
        "The API address. Default: https://hippocampus.thalius.ai/api/v1. Must use https.",
    );
    item(
        &mut r,
        "HIPPO_TOKEN_STORE",
        "Set to file to keep the sign-in in a file on macOS too, instead of the Keychain.",
    );
    item(
        &mut r,
        "HIPPO_CONFIG_DIR",
        "Where hippo keeps its settings and, on Linux and Windows, the sign-in.",
    );
    item(
        &mut r,
        "HTTPS_PROXY, NO_PROXY",
        "A proxy to reach Hippocampus through.",
    );
    item(
        &mut r,
        "HIPPO_AI_PROVIDER, HIPPO_AI_MODEL",
        "The AI that writes answers (anthropic, gemini, openai, vertex or ollama) and its model, instead of hippo setup.",
    );
    item(
        &mut r,
        "ANTHROPIC_API_KEY, GEMINI_API_KEY, OPENAI_API_KEY, OLLAMA_HOST",
        "The provider's key, or where Ollama runs.",
    );
    item(
        &mut r,
        "GOOGLE_CLOUD_PROJECT, GOOGLE_CLOUD_LOCATION, GOOGLE_OAUTH_ACCESS_TOKEN",
        "For Vertex AI: the Google Cloud project, its region (default global) and, instead of the gcloud sign-in, an access token.",
    );
    item(&mut r, "NO_COLOR", "Turns colours off, as --no-color.");

    section(&mut r, "FILES");
    item(
        &mut r,
        "~/.config/hippo/ (Linux), ~/Library/Application Support/ai.thalius.hippo/ (macOS), %APPDATA%\\thalius\\hippo\\config\\ (Windows)",
        "Settings (config.json) and, on Linux, the sign-in (tokens-<profile>_<host>.json, readable only by you).",
    );
    item(
        &mut r,
        "%LOCALAPPDATA%\\thalius\\hippo\\data\\ (Windows)",
        "The sign-in on Windows (tokens-<profile>_<host>.json), in the local profile that only you can read and that never roams to other computers.",
    );
    item(
        &mut r,
        "macOS Keychain, item hippo-cli",
        "The sign-in on macOS.",
    );

    section(&mut r, "EXIT STATUS");
    for (code, what) in [
        ("0", "Success."),
        ("1", "Error."),
        ("2", "Bad input: a missing file, a wrong id or option."),
        (
            "3",
            "Not signed in, or the sign-in expired. Run hippo login.",
        ),
        ("4", "Not enough credits."),
        ("5", "Not found."),
        ("6", "No access."),
        ("7", "Too many requests; try again shortly."),
        ("8", "No connection to Hippocampus."),
    ] {
        item(&mut r, code, what);
    }

    section(&mut r, "SEE ALSO");
    r.control("PP", []).text([
        bold("hippo-login"),
        roman("(1), "),
        bold("hippo-search"),
        roman("(1), "),
        bold("hippo-ingest"),
        roman("(1), "),
        bold("hippo-cli"),
        roman("(1). Developer documentation: "),
        italic("https://www.thalius.ai/developers"),
        roman("."),
    ]);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_page_has_hand_written_sections() {
        let mut out = Vec::new();
        render_main(clap::Command::new("hippo").about("x"), &mut out).unwrap();
        let s = String::from_utf8(out).unwrap();
        for sec in ["EXAMPLES", "ENVIRONMENT", "EXIT STATUS", "FILES"] {
            assert!(s.contains(sec), "missing {sec}");
        }
    }
}
