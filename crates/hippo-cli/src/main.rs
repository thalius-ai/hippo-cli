mod ai_cmd;
mod chat;
mod commands;
mod ingest;
mod listing;
mod man;
mod model;
mod output;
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
#[command(name = "hippo", version, about, after_help = AFTER_HELP, propagate_version = true)]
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
enum AiAction {
    /// Pick the provider, give its key (kept in the Keychain or a private file) and the model.
    Setup {
        /// anthropic, gemini, openai or ollama.
        #[arg(long)]
        provider: Option<String>,
        /// Model name; each provider has a default.
        #[arg(long)]
        model: Option<String>,
    },
    /// Which AI writes the answers.
    Status,
    /// Remove saved AI keys and the choice.
    Forget {
        /// Only this provider's key.
        provider: Option<String>,
    },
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
    /// Choose the AI that writes chat answers: Anthropic, Gemini, OpenAI or Ollama.
    Ai {
        #[command(subcommand)]
        action: AiAction,
    },
    /// Import files into a folder.
    Ingest {
        /// Files, or folders with --recursive.
        #[arg(required = true)]
        paths: Vec<PathBuf>,
        /// Folder to import into (created if it does not exist).
        #[arg(long, short)]
        folder: String,
        /// Import every file inside the given folders.
        #[arg(long, short)]
        recursive: bool,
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
    /// Call a reading tool of the Hippocampus MCP server and print its text.
    #[command(hide = true)]
    Mcp {
        /// open, read or find.
        tool: String,
        /// Arguments as JSON, e.g. '{"address": "/"}'.
        #[arg(default_value = "{}")]
        args: String,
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
        Command::Ai { action } => match action {
            AiAction::Setup { provider, model } => ai_cmd::setup(provider, model).await,
            AiAction::Status => ai_cmd::status(json).await,
            AiAction::Forget { provider } => ai_cmd::forget(provider).await,
        },
        Command::Ingest {
            paths,
            folder,
            recursive,
            no_wait,
        } => ingest::run(&client, &paths, &folder, recursive, !no_wait, json).await,
        Command::Job { id } => commands::job(&client, &id, json).await,
        Command::Info { id } => commands::info(&client, &id, json).await,
        Command::Pdf { id, output, force } => {
            commands::pdf(&client, &id, output, force, json).await
        }
        Command::Cli => tui::run(client).await,
        Command::Api { method, path, data } => {
            commands::api(&client, &method, &path, data.as_deref()).await
        }
        Command::Mcp { tool, args } => {
            let args: serde_json::Value = serde_json::from_str(&args).map_err(|e| {
                hippo_core::Error::InvalidInput(format!("arguments are not JSON: {e}"))
            })?;
            println!("{}", client.mcp_call(&tool, args).await?);
            Ok(())
        }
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
