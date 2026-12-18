mod ai_cmd;
mod chat;
mod commands;
mod ingest;
mod man;
mod model;
mod output;
mod preview;
mod tui;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::Shell;
use hippo_core::{Client, Settings};

const AFTER_HELP: &str = "\
Exit codes: 0 ok · 1 error · 2 bad input · 3 not signed in · 4 out of credits
            5 not found · 6 no access · 7 too many requests · 8 no connection

Environment:
  HIPPO_TOKEN                      use this access token instead of `hippo login`
  HIPPO_CLIENT_ID, HIPPO_CLIENT_SECRET
                                   sign in as an API client (Settings → API clients), for CI
  HIPPO_PROFILE                    sign-in profile (default: default)
  HIPPO_TOKEN_STORE=file           keep the sign-in in a private file instead of the keychain
  NO_COLOR                         no colours";

/// Hippocampus in your terminal: search, import and browse your workspace's documents.
///
/// hippo is the command-line client for Hippocampus, the shared memory of your team's documents.
/// It signs in as you, sees exactly what you can see in the web app, and works the same in scripts
/// (--json, stable exit codes) and in the full-screen app, hippo cli.
#[derive(Parser)]
#[command(name = "hippo", bin_name = "hippo", version, about, after_help = AFTER_HELP, propagate_version = true)]
struct Cli {
    /// Print machine-readable JSON instead of text.
    #[arg(long, global = true)]
    json: bool,

    /// Sign-in profile, for several accounts or workspaces.
    #[arg(long, global = true, value_name = "NAME")]
    profile: Option<String>,

    /// No colours.
    #[arg(long, global = true)]
    no_color: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Sign in with a code you confirm in the browser.
    Login {
        /// Do not open the browser; just print the address and code.
        #[arg(long)]
        no_browser: bool,
    },
    /// Sign out and revoke this computer's access.
    Logout,
    /// Who and where you are signed in, plan and credits.
    #[command(alias = "whoami")]
    Status,
    /// Plan, credits left and prices.
    Credits,
    /// List folders, or show one folder's summary.
    Ls {
        /// Folder name.
        folder: Option<String>,
    },
    /// Search the documents you can read (uses credits).
    Search {
        /// What you are looking for, in any language.
        #[arg(required = true, num_args = 1..)]
        query: Vec<String>,
        /// Only this folder.
        #[arg(long, short)]
        folder: Option<String>,
        /// Only documents with this tag (repeat for more).
        #[arg(long = "tag", value_name = "TAG")]
        tags: Vec<String>,
        /// With several tags: match all of them (default: any).
        #[arg(long)]
        all_tags: bool,
        /// Only these documents (repeat for more, up to 50).
        #[arg(long = "doc", value_name = "ID")]
        documents: Vec<String>,
        /// Show whole extracts instead of the first lines.
        #[arg(long, short)]
        long: bool,
    },
    /// Ask a question; your own AI writes the answer from Hippocampus extracts (one search).
    Ask {
        /// The question, in any language.
        #[arg(required = true, num_args = 1..)]
        question: Vec<String>,
        /// Only this folder.
        #[arg(long, short)]
        folder: Option<String>,
    },
    /// Choose the AI that writes the answers: Anthropic, Gemini, OpenAI, Vertex AI or Ollama.
    Setup {
        /// anthropic, gemini, openai, vertex or ollama.
        #[arg(long)]
        provider: Option<String>,
        /// Model name; each provider has a default.
        #[arg(long)]
        model: Option<String>,
        /// Show which AI and model are in use.
        #[arg(long, conflicts_with_all = ["forget", "provider", "model"])]
        status: bool,
        /// Remove the saved keys and choice.
        #[arg(long, conflicts_with_all = ["provider", "model"])]
        forget: bool,
    },
    /// Import files into a folder.
    Ingest {
        /// Files, or folders with --recursive.
        #[arg(required = true)]
        paths: Vec<PathBuf>,
        /// Folder to import into (created if it does not exist).
        #[arg(long, short, required_unless_present = "dry_run")]
        folder: Option<String>,
        /// Import every file inside the given folders.
        #[arg(long, short)]
        recursive: bool,
        /// Also import online-only files of Google Drive, OneDrive, Dropbox or iCloud Drive:
        /// the cloud app downloads each one first. Without this they are left out.
        #[arg(long)]
        download: bool,
        /// Only show what would be imported and what would be left out. Nothing is
        /// imported or downloaded, and no credits are used.
        #[arg(long)]
        dry_run: bool,
        /// Return after the upload; do not wait for the import to finish.
        #[arg(long)]
        no_wait: bool,
    },
    /// Show an import's state.
    Job {
        /// Job id printed by `hippo ingest`.
        id: String,
    },
    /// A document's title, tags and date.
    Info {
        /// Document id.
        id: String,
    },
    /// Download a document's original PDF.
    Pdf {
        /// Document id.
        id: String,
        /// Where to save it ("-" for standard output).
        #[arg(long, short)]
        output: Option<PathBuf>,
        /// Replace an existing file.
        #[arg(long)]
        force: bool,
    },
    /// The full-screen app: search, browse and import in one place.
    Cli,
    /// Call any API route and print the JSON answer.
    Api {
        /// GET or POST.
        #[arg(value_parser = ["GET", "POST", "get", "post"])]
        method: String,
        /// Path under /api/v1, for example /folders.
        path: String,
        /// JSON body for POST.
        #[arg(long, short)]
        data: Option<String>,
    },
    /// The cloud drives that sync to this computer (Google Drive, OneDrive, Dropbox, iCloud Drive, Box).
    #[command(hide = true)]
    Places {
        /// Also count each drive's files: on this computer or online only. Reads names
        /// and sizes only; no file is opened or downloaded.
        #[arg(long)]
        count: bool,
    },
    /// Print shell completions (bash, zsh, fish, elvish, powershell).
    Completions { shell: Shell },
    /// Print the man page, or write all man pages into a folder.
    #[command(hide = true)]
    Man {
        /// Write hippo.1 and one page per command here.
        #[arg(long)]
        dir: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    // Behave like other command-line tools when output is cut short (`hippo ask … | head`):
    // stop quietly instead of failing on a closed pipe.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    // Windows 10 consoles show colours only once virtual-terminal processing is on;
    // where it cannot be turned on, print plain text instead of escape codes.
    #[cfg(windows)]
    if !ratatui::crossterm::ansi_support::supports_ansi() {
        owo_colors::set_override(false);
    }
    let cli = Cli::parse();
    if cli.no_color {
        owo_colors::set_override(false);
    }
    match &cli.command {
        Command::Completions { shell } => {
            clap_complete::generate(*shell, &mut Cli::command(), "hippo", &mut std::io::stdout());
            return ExitCode::SUCCESS;
        }
        Command::Man { dir } => {
            let res = match dir {
                Some(d) => man::write_all(Cli::command(), d),
                None => man::render_main(Cli::command(), &mut std::io::stdout()),
            };
            return if res.is_ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            };
        }
        _ => {}
    }
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("hippo: {e}");
            return ExitCode::FAILURE;
        }
    };
    match rt.block_on(run(cli)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let code = e
                .downcast_ref::<hippo_core::Error>()
                .map(|h| h.exit_code())
                .unwrap_or(1);
            eprintln!("{} {e}", output::err_accent("hippo:"));
            ExitCode::from(code as u8)
        }
    }
}

async fn run(cli: Cli) -> anyhow::Result<()> {
    let settings = Settings::from_env(cli.profile.clone())?;
    let client = Client::new(settings)?;
    let json = cli.json;
    match cli.command {
        Command::Login { no_browser } => commands::login(&client, no_browser, json).await,
        Command::Logout => commands::logout(&client, json).await,
        Command::Status => commands::status(&client, json).await,
        Command::Credits => commands::credits(&client, json).await,
        Command::Ls { folder } => commands::ls(&client, folder.as_deref(), json).await,
        Command::Search {
            query,
            folder,
            tags,
            all_tags,
            documents,
            long,
        } => {
            let req = hippo_core::api::SearchRequest {
                query: query.join(" "),
                folder_name: folder,
                tag_mode: (!tags.is_empty())
                    .then(|| if all_tags { "all" } else { "any" }.to_string()),
                tags: (!tags.is_empty()).then_some(tags),
                document_ids: (!documents.is_empty()).then_some(documents),
            };
            commands::search(&client, &req, long, json).await
        }
        Command::Ask { question, folder } => {
            ai_cmd::ask(&client, &question.join(" "), folder, json).await
        }
        Command::Setup {
            provider,
            model,
            status,
            forget,
        } => {
            if status {
                ai_cmd::status(json).await
            } else if forget {
                ai_cmd::forget(None).await
            } else {
                ai_cmd::setup(provider, model).await
            }
        }
        Command::Ingest {
            paths,
            folder,
            recursive,
            download,
            dry_run,
            no_wait,
        } => {
            if dry_run {
                return preview::dry_run(&paths, recursive, download, json);
            }
            let folder = folder.unwrap_or_default();
            let opts = ingest::Options {
                recursive,
                download,
                wait: !no_wait,
                json,
            };
            ingest::run(&client, &paths, &folder, opts).await
        }
        Command::Job { id } => commands::job(&client, &id, json).await,
        Command::Info { id } => commands::info(&client, &id, json).await,
        Command::Pdf { id, output, force } => {
            commands::pdf(&client, &id, output, force, json).await
        }
        Command::Cli => tui::run(client).await,
        Command::Api { method, path, data } => {
            commands::api(&client, &method, &path, data.as_deref()).await
        }
        Command::Places { count } => preview::places(count, json),
        Command::Completions { .. } | Command::Man { .. } => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }
}
