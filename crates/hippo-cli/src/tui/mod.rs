//! `hippo cli`: one full-screen app with four views: Chat, Search, Browse and Import.
//! The UI loop runs on a blocking thread; API and AI calls run as tokio tasks and
//! report back over a channel, so the screen never freezes.

pub(crate) mod files;
mod views;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use hippo_core::Client;
use hippo_core::ai::{self, AiConfig, Provider};
use hippo_core::api::SearchRequest;
use hippo_core::clouds;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::chat::{self, Exchange};
use crate::ingest::{self, Stage};
use crate::model::{self, Hit, Plan};
use files::Picker;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Chat,
    Search,
    Browse,
    Import,
}

pub enum Msg {
    Plan(Result<Plan, String>),
    Hits(u64, Result<Vec<Hit>, String>),
    ChatHits(u64, Vec<Hit>),
    ChatText(u64, String),
    ChatDone(u64, Result<String, String>),
    Folders(Result<Vec<String>, String>),
    Summary(String, Result<String, String>),
    ImportStage(usize, Stage),
    SetupModels(Result<Vec<String>, String>),
    SetupSaved(Result<AiConfig, String>),
    SetupProject(Option<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatState {
    Searching,
    Writing,
    Done,
    Failed(String),
}

pub struct ChatItem {
    pub question: String,
    pub answer: String,
    pub hits: Vec<Hit>,
    pub state: ChatState,
}

/// One row of the Browse view: a folder directly inside the current one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderRow {
    pub name: String,
    pub path: String,
    pub has_children: bool,
}

/// The in-app AI setup shown in Chat: provider, then key, then model.
pub enum Setup {
    Provider {
        sel: usize,
    },
    Key {
        provider: Provider,
        input: String,
        error: Option<String>,
    },
    /// Vertex AI: the Google Cloud project and region (field 0 or 1 is being typed).
    Vertex {
        project: String,
        region: String,
        field: usize,
        error: Option<String>,
    },
    Checking {
        provider: Provider,
        set: ai::Settings,
    },
    Model {
        provider: Provider,
        set: ai::Settings,
        models: Vec<String>,
        sel: usize,
    },
    Saving,
}

pub struct ImportItem {
    pub name: String,
    pub stage: Stage,
}

pub struct App {
    pub tab: Tab,
    pub editing: bool,
    pub tick: usize,
    pub status: Option<(String, bool)>,
    pub plan: Option<Plan>,
    pub accepted: Vec<String>,
    // Chat
    pub ai: Result<AiConfig, String>,
    pub setup: Option<Setup>,
    pub chat_input: String,
    pub chat: Vec<ChatItem>,
    pub chat_scope: Option<String>,
    pub chat_scroll: u16,
    chat_seq: u64,
    // Search
    pub query: String,
    pub filter: Option<String>,
    pub hits: Vec<Hit>,
    pub hit_sel: usize,
    pub searching: bool,
    pub searched: bool,
    seq: u64,
    // Browse
    pub folders: Option<Result<Vec<String>, String>>,
    pub browse_path: String,
    pub browse_sel: usize,
    pub summaries: HashMap<String, Result<String, String>>,
    // Import
    pub target: String,
    pub picker: Picker,
    pub picking: bool,
    pub imports: Vec<ImportItem>,
    quit: bool,
    client: Arc<Client>,
    rt: Handle,
    tx: UnboundedSender<Msg>,
}

pub async fn run(client: Client) -> anyhow::Result<()> {
    // Fail early, before the screen switches, if nobody is signed in.
    let plan = client.entitlement().await?;
    let ai = AiConfig::load().await.map_err(|e| e.to_string());
    let (tx, rx) = unbounded_channel();
    let accepted = model::accepted_types(&plan);
    let start = std::env::current_dir()
        .ok()
        .or_else(files::home_dir)
        .unwrap_or_else(|| PathBuf::from("/"));
    let mut app = App {
        tab: Tab::Chat,
        editing: true,
        tick: 0,
        status: None,
        plan: Some(model::plan(&plan)),
        picker: Picker::new(start, &accepted),
        accepted,
        setup: ai.is_err().then_some(Setup::Provider { sel: 0 }),
        ai,
        chat_input: String::new(),
        chat: Vec::new(),
        chat_scope: None,
        chat_scroll: 0,
        chat_seq: 0,
        query: String::new(),
        filter: None,
        hits: Vec::new(),
        hit_sel: 0,
        searching: false,
        searched: false,
        seq: 0,
        folders: None,
        browse_path: String::new(),
        browse_sel: 0,
        summaries: HashMap::new(),
        target: String::new(),
        picking: true,
        imports: Vec::new(),
        quit: false,
        client: Arc::new(client),
        rt: Handle::current(),
        tx,
    };
    tokio::task::spawn_blocking(move || app.ui_loop(rx)).await??;
    Ok(())
}

/// The folders directly inside `path` ("" is the top), built from the full folder names
/// ("Drive Test/QA skill run"); a parent that only exists through its children is shown too.
pub fn children(all: &[String], path: &str) -> Vec<FolderRow> {
    let mut rows: Vec<FolderRow> = Vec::new();
    for f in all {
        let rest = if path.is_empty() {
            Some(f.as_str())
        } else {
            f.strip_prefix(path).and_then(|r| r.strip_prefix('/'))
        };
        let Some(rest) = rest.filter(|r| !r.is_empty()) else {
            continue;
        };
        let (name, deeper) = match rest.split_once('/') {
            Some((n, _)) => (n, true),
            None => (rest, false),
        };
        let full = if path.is_empty() {
            name.to_string()
        } else {
            format!("{path}/{name}")
        };
        match rows.iter_mut().find(|r| r.path == full) {
            Some(r) => r.has_children |= deeper,
            None => rows.push(FolderRow {
                name: name.to_string(),
                path: full,
                has_children: deeper,
            }),
        }
    }
    rows.sort_by_key(|r| r.name.to_lowercase());
    rows
}

impl App {
    fn ui_loop(&mut self, mut rx: UnboundedReceiver<Msg>) -> anyhow::Result<()> {
        let mut terminal = ratatui::init();
        let result = (|| -> anyhow::Result<()> {
            while !self.quit {
                while let Ok(msg) = rx.try_recv() {
                    self.apply(msg);
                }
                terminal.draw(|f| views::draw(f, self))?;
                if event::poll(Duration::from_millis(80))? {
                    match event::read()? {
                        Event::Key(k) if k.kind == KeyEventKind::Press => self.on_key(k),
                        Event::Paste(p) => self.on_paste(&p),
                        _ => {}
                    }
                }
                self.tick = self.tick.wrapping_add(1);
            }
            Ok(())
        })();
        ratatui::restore();
        result
    }

    fn spawn<F>(&self, fut: F)
    where
        F: std::future::Future<Output = Msg> + Send + 'static,
    {
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let _ = tx.send(fut.await);
        });
    }

    pub fn say(&mut self, text: impl Into<String>, error: bool) {
        self.status = Some((text.into(), error));
    }

    fn refresh_plan(&self) {
        let c = self.client.clone();
        self.spawn(async move {
            Msg::Plan(
                c.entitlement()
                    .await
                    .map(|v| model::plan(&v))
                    .map_err(|e| e.to_string()),
            )
        });
    }

    fn apply(&mut self, msg: Msg) {
        match msg {
            Msg::Plan(Ok(p)) => self.plan = Some(p),
            Msg::Plan(Err(_)) => {}
            Msg::Hits(seq, r) if seq == self.seq => {
                self.searching = false;
                self.searched = true;
                match r {
                    Ok(h) => {
                        self.say(format!("{} extracts", h.len()), false);
                        self.hits = h;
                    }
                    Err(e) => {
                        self.hits.clear();
                        self.say(e, true);
                    }
                }
                self.hit_sel = 0;
                self.refresh_plan();
            }
            Msg::Hits(..) => {}
            Msg::ChatHits(seq, hits) if seq == self.chat_seq => {
                if let Some(item) = self.chat.last_mut() {
                    item.hits = hits;
                    item.state = ChatState::Writing;
                }
            }
            Msg::ChatText(seq, t) if seq == self.chat_seq => {
                if let Some(item) = self.chat.last_mut() {
                    item.answer.push_str(&t);
                }
            }
            Msg::ChatDone(seq, r) if seq == self.chat_seq => {
                if let Some(item) = self.chat.last_mut() {
                    item.state = match r {
                        Ok(_) => ChatState::Done,
                        Err(e) => ChatState::Failed(e),
                    };
                }
                self.refresh_plan();
            }
            Msg::ChatHits(..) | Msg::ChatText(..) | Msg::ChatDone(..) => {}
            Msg::Folders(r) => {
                self.folders = Some(r);
                self.browse_sel = self.browse_sel.min(self.rows().len().saturating_sub(1));
                self.load_summary();
            }
            Msg::Summary(name, r) => {
                self.summaries.insert(name, r);
            }
            Msg::SetupModels(r) => {
                if let Some(Setup::Checking { provider, set }) = self.setup.take() {
                    let mut back = |error: String, set: ai::Settings| match provider {
                        Provider::Vertex => Setup::Vertex {
                            project: set.vertex_project,
                            region: set.vertex_region,
                            field: 0,
                            error: Some(error),
                        },
                        p if p.needs_key() => Setup::Key {
                            provider,
                            input: set.key.unwrap_or_default(),
                            error: Some(error),
                        },
                        _ => {
                            self.status = Some((error, true));
                            Setup::Provider {
                                sel: Provider::ALL
                                    .iter()
                                    .position(|x| *x == provider)
                                    .unwrap_or(0),
                            }
                        }
                    };
                    self.setup = Some(match r {
                        Ok(models) if !models.is_empty() => Setup::Model {
                            provider,
                            set,
                            models,
                            sel: 0,
                        },
                        Ok(_) => back("No models found.".into(), set),
                        Err(e) => back(e, set),
                    });
                }
            }
            Msg::SetupProject(p) => {
                if let Some(Setup::Vertex { project, .. }) = self.setup.as_mut() {
                    if project.is_empty() {
                        *project = p.unwrap_or_default();
                    }
                }
            }
            Msg::SetupSaved(r) => match r {
                Ok(cfg) => {
                    self.setup = None;
                    self.say(
                        format!(
                            "Answers by {} · {}. Ask away.",
                            cfg.model,
                            cfg.provider.label()
                        ),
                        false,
                    );
                    self.ai = Ok(cfg);
                    self.editing = true;
                }
                Err(e) => {
                    self.setup = Some(Setup::Provider { sel: 0 });
                    self.say(e, true);
                }
            },
            Msg::ImportStage(i, stage) => {
                if let Some(item) = self.imports.get_mut(i) {
                    item.stage = stage;
                }
                if self.import_done() {
                    let ok = self
                        .imports
                        .iter()
                        .filter(|i| i.stage == Stage::Done)
                        .count();
                    self.say(
                        format!(
                            "{ok} of {} imported into {}",
                            self.imports.len(),
                            self.target
                        ),
                        false,
                    );
                    self.refresh_plan();
                    self.summaries.remove(&self.target);
                    self.load_folders();
                }
            }
        }
    }

    // ---------- Chat ----------

    fn send_chat(&mut self) {
        let question = self.chat_input.trim().to_string();
        if question.is_empty() {
            return;
        }
        let cfg = match &self.ai {
            Ok(c) => c.clone(),
            Err(e) => {
                self.say(e.clone(), true);
                return;
            }
        };
        if self
            .chat
            .last()
            .is_some_and(|c| matches!(c.state, ChatState::Searching | ChatState::Writing))
        {
            self.say("Wait for the answer, or press Ctrl+N for a new chat.", true);
            return;
        }
        let history: Vec<Exchange> = self
            .chat
            .iter()
            .filter(|c| c.state == ChatState::Done)
            .map(|c| Exchange {
                question: c.question.clone(),
                answer: c.answer.clone(),
            })
            .collect();
        self.chat.push(ChatItem {
            question: question.clone(),
            answer: String::new(),
            hits: vec![],
            state: ChatState::Searching,
        });
        self.chat_input.clear();
        self.chat_scroll = 0;
        self.status = None;
        self.chat_seq += 1;
        let seq = self.chat_seq;
        let c = self.client.clone();
        let tx = self.tx.clone();
        let scope = self.chat_scope.clone();
        self.rt.spawn(async move {
            let tx_hits = tx.clone();
            let tx_text = tx.clone();
            let r = chat::ask(
                &c,
                &cfg,
                &history,
                &question,
                scope,
                |h| {
                    let _ = tx_hits.send(Msg::ChatHits(seq, h.to_vec()));
                },
                |t| {
                    let _ = tx_text.send(Msg::ChatText(seq, t.to_string()));
                },
            )
            .await;
            let _ = tx.send(Msg::ChatDone(
                seq,
                r.map(|(a, _)| a).map_err(|e| e.to_string()),
            ));
        });
    }

    // ---------- AI setup (inside Chat) ----------

    fn base_settings() -> ai::Settings {
        ai::Settings {
            ollama_url: std::env::var("OLLAMA_HOST")
                .ok()
                .map(|h| {
                    if h.starts_with("http") {
                        h
                    } else {
                        format!("http://{h}")
                    }
                })
                .unwrap_or_else(|| "http://127.0.0.1:11434".into()),
            vertex_region: "global".into(),
            ..Default::default()
        }
    }

    /// Checks the key (or sign-in) by listing the models; `set.key` holds only a typed key.
    fn check(&mut self, provider: Provider, set: ai::Settings) {
        let mut probe = set.clone();
        if probe.key.is_none() {
            probe.key = ai::env_key(provider);
        }
        self.setup = Some(Setup::Checking { provider, set });
        self.spawn(async move {
            Msg::SetupModels(
                ai::list_models(provider, &probe)
                    .await
                    .map_err(|e| e.to_string()),
            )
        });
    }

    fn setup_key(&mut self, k: KeyEvent) {
        let can_cancel = self.ai.is_ok();
        let Some(step) = self.setup.take() else {
            return;
        };
        self.status = None;
        let n = Provider::ALL.len();
        self.setup = Some(match step {
            Setup::Provider { sel } => match k.code {
                KeyCode::Up | KeyCode::Char('k') => Setup::Provider {
                    sel: sel.saturating_sub(1),
                },
                KeyCode::Down | KeyCode::Char('j') => Setup::Provider {
                    sel: (sel + 1).min(n - 1),
                },
                KeyCode::Char(c)
                    if c.is_ascii_digit() && (1..=n).contains(&(c as usize - '0' as usize)) =>
                {
                    Setup::Provider {
                        sel: c as usize - '1' as usize,
                    }
                }
                KeyCode::Enter | KeyCode::Right => match Provider::ALL[sel] {
                    Provider::Vertex => {
                        self.spawn(async { Msg::SetupProject(ai::gcloud_project().await) });
                        Setup::Vertex {
                            project: String::new(),
                            region: "global".into(),
                            field: 0,
                            error: None,
                        }
                    }
                    p if p.needs_key() => Setup::Key {
                        provider: p,
                        input: String::new(),
                        error: None,
                    },
                    p => {
                        self.check(p, Self::base_settings());
                        return;
                    }
                },
                KeyCode::Esc if can_cancel => return,
                _ => Setup::Provider { sel },
            },
            Setup::Key {
                provider,
                mut input,
                mut error,
            } => match k.code {
                KeyCode::Enter => {
                    if input.trim().is_empty() && ai::env_key(provider).is_none() {
                        Setup::Key {
                            provider,
                            input,
                            error: Some("Paste the key first.".into()),
                        }
                    } else {
                        let mut set = Self::base_settings();
                        set.key = (!input.trim().is_empty()).then(|| input.trim().to_string());
                        self.check(provider, set);
                        return;
                    }
                }
                KeyCode::Esc | KeyCode::Left if input.is_empty() || k.code == KeyCode::Esc => {
                    Setup::Provider {
                        sel: Provider::ALL
                            .iter()
                            .position(|p| *p == provider)
                            .unwrap_or(0),
                    }
                }
                KeyCode::Backspace => {
                    input.pop();
                    Setup::Key {
                        provider,
                        input,
                        error: None,
                    }
                }
                KeyCode::Char('u') if k.modifiers.contains(KeyModifiers::CONTROL) => Setup::Key {
                    provider,
                    input: String::new(),
                    error: None,
                },
                KeyCode::Char(c) => {
                    input.push(c);
                    error = None;
                    Setup::Key {
                        provider,
                        input,
                        error,
                    }
                }
                _ => Setup::Key {
                    provider,
                    input,
                    error,
                },
            },
            Setup::Vertex {
                mut project,
                mut region,
                field,
                error,
            } => {
                let text = if field == 0 {
                    &mut project
                } else {
                    &mut region
                };
                match k.code {
                    KeyCode::Tab | KeyCode::Down | KeyCode::Up => Setup::Vertex {
                        project,
                        region,
                        field: 1 - field,
                        error,
                    },
                    KeyCode::Enter if field == 0 => Setup::Vertex {
                        project,
                        region,
                        field: 1,
                        error: None,
                    },
                    KeyCode::Enter => {
                        if project.trim().is_empty() {
                            Setup::Vertex {
                                project,
                                region,
                                field: 0,
                                error: Some("Type the project id.".into()),
                            }
                        } else {
                            let mut set = Self::base_settings();
                            set.vertex_project = project.trim().to_string();
                            set.vertex_region = if region.trim().is_empty() {
                                "global".into()
                            } else {
                                region.trim().to_string()
                            };
                            self.check(Provider::Vertex, set);
                            return;
                        }
                    }
                    KeyCode::Esc => Setup::Provider {
                        sel: Provider::ALL
                            .iter()
                            .position(|p| *p == Provider::Vertex)
                            .unwrap_or(0),
                    },
                    KeyCode::Backspace => {
                        text.pop();
                        Setup::Vertex {
                            project,
                            region,
                            field,
                            error: None,
                        }
                    }
                    KeyCode::Char(c) => {
                        text.push(c);
                        Setup::Vertex {
                            project,
                            region,
                            field,
                            error: None,
                        }
                    }
                    _ => Setup::Vertex {
                        project,
                        region,
                        field,
                        error,
                    },
                }
            }
            Setup::Checking { provider, set } => Setup::Checking { provider, set },
            Setup::Model {
                provider,
                set,
                models,
                sel,
            } => match k.code {
                KeyCode::Up | KeyCode::Char('k') => Setup::Model {
                    provider,
                    set,
                    models,
                    sel: sel.saturating_sub(1),
                },
                KeyCode::Down | KeyCode::Char('j') => {
                    let last = models.len().saturating_sub(1);
                    Setup::Model {
                        provider,
                        set,
                        models,
                        sel: (sel + 1).min(last),
                    }
                }
                KeyCode::Enter | KeyCode::Right => {
                    let model = models[sel].clone();
                    self.spawn(async move {
                        Msg::SetupSaved(
                            ai::save_choice(provider, &model, &set)
                                .await
                                .map_err(|e| e.to_string()),
                        )
                    });
                    Setup::Saving
                }
                KeyCode::Esc | KeyCode::Left => match provider {
                    Provider::Vertex => Setup::Vertex {
                        project: set.vertex_project,
                        region: set.vertex_region,
                        field: 0,
                        error: None,
                    },
                    p if p.needs_key() => Setup::Key {
                        provider,
                        input: set.key.unwrap_or_default(),
                        error: None,
                    },
                    _ => Setup::Provider {
                        sel: Provider::ALL
                            .iter()
                            .position(|x| *x == provider)
                            .unwrap_or(0),
                    },
                },
                _ => Setup::Model {
                    provider,
                    set,
                    models,
                    sel,
                },
            },
            Setup::Saving => Setup::Saving,
        });
    }

    // ---------- Search ----------

    fn run_search(&mut self) {
        let q = self.query.trim().to_string();
        if q.is_empty() {
            return;
        }
        self.seq += 1;
        self.searching = true;
        self.editing = false;
        self.status = None;
        let seq = self.seq;
        let req = SearchRequest {
            query: q,
            folder_name: self.filter.clone(),
            ..Default::default()
        };
        let c = self.client.clone();
        self.spawn(async move {
            Msg::Hits(
                seq,
                c.search(&req)
                    .await
                    .map(|v| model::hits(&v))
                    .map_err(|e| e.to_string()),
            )
        });
    }

    // ---------- Browse ----------

    fn load_folders(&self) {
        let c = self.client.clone();
        self.spawn(async move {
            let r = c
                .folders()
                .await
                .map(|v| model::folders(&v).into_iter().map(|f| f.name).collect())
                .map_err(|e| e.to_string());
            Msg::Folders(r)
        });
    }

    /// The folders inside the one Browse is in.
    pub fn rows(&self) -> Vec<FolderRow> {
        match &self.folders {
            Some(Ok(all)) => children(all, &self.browse_path),
            _ => Vec::new(),
        }
    }

    pub fn selected_row(&self) -> Option<FolderRow> {
        self.rows().into_iter().nth(self.browse_sel)
    }

    /// Whether a folder with this exact name exists (a parent shown only through its
    /// children has no summary of its own).
    pub fn is_real_folder(&self, path: &str) -> bool {
        matches!(&self.folders, Some(Ok(all)) if all.iter().any(|f| f == path))
    }

    fn load_summary(&mut self) {
        let Some(row) = self.selected_row() else {
            return;
        };
        if self.summaries.contains_key(&row.path) || !self.is_real_folder(&row.path) {
            return;
        }
        self.summaries.insert(row.path.clone(), Ok(String::new()));
        let c = self.client.clone();
        self.spawn(async move {
            let r = c
                .folder_summary(&row.path)
                .await
                .map(|v| model::folder_summary(&v))
                .map_err(|e| e.to_string());
            Msg::Summary(row.path, r)
        });
    }

    fn browse_forward(&mut self) {
        match self.selected_row() {
            Some(row) if row.has_children => {
                self.browse_path = row.path;
                self.browse_sel = 0;
                self.load_summary();
            }
            Some(_) => self.say("No folders inside this one.", false),
            None => {}
        }
    }

    fn browse_back(&mut self) {
        if self.browse_path.is_empty() {
            return;
        }
        let came_from = std::mem::take(&mut self.browse_path);
        self.browse_path = came_from
            .rsplit_once('/')
            .map(|(p, _)| p.to_string())
            .unwrap_or_default();
        self.browse_sel = self
            .rows()
            .iter()
            .position(|r| r.path == came_from)
            .unwrap_or(0);
        self.load_summary();
    }

    /// The folder "chat / search / import here" applies to: the highlighted one, else the one open.
    fn browse_folder(&self) -> Option<String> {
        self.selected_row()
            .map(|r| r.path)
            .or_else(|| (!self.browse_path.is_empty()).then(|| self.browse_path.clone()))
    }

    // ---------- Import ----------

    fn start_import(&mut self) {
        self.begin_import(None)
    }

    /// `download`: None asks first when marked files are online only; Some(true)
    /// downloads them, Some(false) leaves them out.
    fn begin_import(&mut self, download: Option<bool>) {
        if self.imports.iter().any(|i| !i.stage.finished()) {
            self.say("An import is still running.", true);
            return;
        }
        let chosen = self.picker.chosen();
        if chosen.is_empty() {
            self.say("Mark files or folders with Space, then press Enter.", true);
            return;
        }
        let folder = self.target.trim().to_string();
        if folder.is_empty() {
            self.editing = true;
            self.say(
                "Type the Hippocampus folder to import into, then press Enter.",
                true,
            );
            return;
        }
        let mut files = match ingest::collect_files(&chosen, true) {
            Ok(f) => f,
            Err(e) => {
                self.say(e.to_string(), true);
                return;
            }
        };
        let online = files::download_of(&files, |f| {
            clouds::online_size(f).filter(|_| ingest::refuse_type(f, &self.accepted).is_none())
        });
        if !online.online.is_empty() {
            match download {
                None => {
                    self.say(online.question(), false);
                    self.picker.confirm = Some(online);
                    return;
                }
                Some(false) => {
                    files.retain(|f| !online.online.contains(f));
                    if files.is_empty() {
                        self.say("Nothing imported: every marked file is online only.", true);
                        return;
                    }
                }
                Some(true) => {}
            }
        }
        self.picking = false;
        self.editing = false;
        self.status = None;
        self.picker.marked.clear();
        self.imports = files
            .iter()
            .map(|f| ImportItem {
                name: ingest::file_name(f),
                stage: Stage::Queued,
            })
            .collect();
        let c = self.client.clone();
        let tx = self.tx.clone();
        let accepted = self.accepted.clone();
        self.rt.spawn(async move {
            let mut jobs = Vec::new();
            for (i, f) in files.iter().enumerate() {
                if let Some(why) = ingest::refuse_type(f, &accepted) {
                    let _ = tx.send(Msg::ImportStage(i, Stage::Failed(why)));
                    continue;
                }
                let first = if clouds::online_size(f).is_some() {
                    Stage::Downloading
                } else {
                    Stage::Uploading
                };
                let _ = tx.send(Msg::ImportStage(i, first));
                match ingest::upload(&c, &folder, f).await {
                    Ok(id) => {
                        let _ =
                            tx.send(Msg::ImportStage(i, Stage::Processing("processing".into())));
                        jobs.push((i, id));
                    }
                    Err(e) => {
                        let _ = tx.send(Msg::ImportStage(i, Stage::Failed(e.to_string())));
                    }
                }
            }
            let started = std::time::Instant::now();
            while !jobs.is_empty() && started.elapsed() < Duration::from_secs(1800) {
                tokio::time::sleep(Duration::from_secs(3)).await;
                let mut still = Vec::new();
                for (i, id) in jobs {
                    let st = ingest::check(&c, &id).await;
                    let fin = st.finished();
                    let _ = tx.send(Msg::ImportStage(i, st));
                    if !fin {
                        still.push((i, id));
                    }
                }
                jobs = still;
            }
        });
    }

    pub fn import_done(&self) -> bool {
        !self.imports.is_empty() && self.imports.iter().all(|i| i.stage.finished())
    }

    // ---------- keys ----------

    fn on_paste(&mut self, p: &str) {
        if let (Tab::Chat, Some(Setup::Key { input, error, .. })) = (self.tab, self.setup.as_mut())
        {
            input.push_str(p.trim());
            *error = None;
            return;
        }
        if !self.editing {
            return;
        }
        let one_line = p.replace(['\n', '\r'], " ");
        match self.tab {
            Tab::Chat => self.chat_input.push_str(&one_line),
            Tab::Search => self.query.push_str(&one_line),
            Tab::Import => self.target.push_str(one_line.trim()),
            Tab::Browse => {}
        }
    }

    fn on_key(&mut self, k: KeyEvent) {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && matches!(k.code, KeyCode::Char('c') | KeyCode::Char('q')) {
            self.quit = true;
            return;
        }
        if ctrl && k.code == KeyCode::Char('n') && self.tab == Tab::Chat {
            self.chat.clear();
            self.chat_seq += 1;
            self.chat_scroll = 0;
            self.editing = true;
            self.say("New chat", false);
            return;
        }
        match k.code {
            KeyCode::F(1) => return self.switch(Tab::Chat),
            KeyCode::F(2) => return self.switch(Tab::Search),
            KeyCode::F(3) => return self.switch(Tab::Browse),
            KeyCode::F(4) => return self.switch(Tab::Import),
            _ => {}
        }
        if self.tab == Tab::Chat && self.setup.is_some() {
            return self.setup_key(k);
        }
        if self.editing {
            return self.on_edit_key(k);
        }
        match k.code {
            KeyCode::Char('1') => return self.switch(Tab::Chat),
            KeyCode::Char('2') => return self.switch(Tab::Search),
            KeyCode::Char('3') => return self.switch(Tab::Browse),
            KeyCode::Char('4') => return self.switch(Tab::Import),
            KeyCode::Char('q') => {
                self.quit = true;
                return;
            }
            _ => {}
        }
        match self.tab {
            Tab::Chat => match k.code {
                KeyCode::Up | KeyCode::Char('k') => {
                    self.chat_scroll = self.chat_scroll.saturating_add(1)
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.chat_scroll = self.chat_scroll.saturating_sub(1)
                }
                KeyCode::PageUp => self.chat_scroll = self.chat_scroll.saturating_add(10),
                KeyCode::PageDown => self.chat_scroll = self.chat_scroll.saturating_sub(10),
                KeyCode::Char('x') => self.chat_scope = None,
                KeyCode::Char('a') => {
                    let sel = self
                        .ai
                        .as_ref()
                        .ok()
                        .and_then(|c| Provider::ALL.iter().position(|p| *p == c.provider))
                        .unwrap_or(0);
                    self.setup = Some(Setup::Provider { sel });
                }
                KeyCode::Enter | KeyCode::Char('/') | KeyCode::Char('e') | KeyCode::Tab => {
                    self.editing = true
                }
                _ => {}
            },
            Tab::Search => match k.code {
                KeyCode::Up | KeyCode::Char('k') => self.hit_sel = self.hit_sel.saturating_sub(1),
                KeyCode::Down | KeyCode::Char('j') => {
                    self.hit_sel = (self.hit_sel + 1).min(self.hits.len().saturating_sub(1))
                }
                KeyCode::Char('/') => {
                    self.query.clear();
                    self.editing = true;
                }
                KeyCode::Char('e') | KeyCode::Enter | KeyCode::Tab => self.editing = true,
                KeyCode::Esc => self.filter = None,
                _ => {}
            },
            Tab::Browse => match k.code {
                KeyCode::Up | KeyCode::Char('k') => {
                    self.browse_sel = self.browse_sel.saturating_sub(1);
                    self.load_summary();
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.browse_sel =
                        (self.browse_sel + 1).min(self.rows().len().saturating_sub(1));
                    self.load_summary();
                }
                KeyCode::Right | KeyCode::Enter | KeyCode::Char('l') => self.browse_forward(),
                KeyCode::Left | KeyCode::Backspace | KeyCode::Char('h') | KeyCode::Esc => {
                    self.browse_back()
                }
                KeyCode::Char('r') => {
                    self.summaries.clear();
                    self.load_folders();
                }
                KeyCode::Char('s') => {
                    self.filter = self.browse_folder();
                    self.query.clear();
                    self.switch(Tab::Search);
                    self.editing = true;
                }
                KeyCode::Char('c') => {
                    self.chat_scope = self.browse_folder();
                    self.switch(Tab::Chat);
                }
                KeyCode::Char('i') => {
                    if let Some(f) = self.browse_folder() {
                        self.target = f;
                    }
                    self.switch(Tab::Import);
                }
                _ => {}
            },
            Tab::Import => {
                if !self.picking {
                    match k.code {
                        KeyCode::Char('n') | KeyCode::Enter if self.import_done() => {
                            self.picking = true;
                            self.imports.clear();
                            let acc = self.accepted.clone();
                            self.picker.load(&acc);
                        }
                        KeyCode::Char('s') if self.import_done() => {
                            self.filter = Some(self.target.clone());
                            self.query.clear();
                            self.switch(Tab::Search);
                            self.editing = true;
                        }
                        KeyCode::Char('c') if self.import_done() => {
                            self.chat_scope = Some(self.target.clone());
                            self.switch(Tab::Chat);
                        }
                        _ => {}
                    }
                    return;
                }
                let acc = self.accepted.clone();
                if self.picker.confirm.take().is_some() {
                    match k.code {
                        KeyCode::Enter => self.begin_import(Some(true)),
                        KeyCode::Char('x') => self.begin_import(Some(false)),
                        _ => self.say("Nothing imported.", false),
                    }
                    return;
                }
                match k.code {
                    KeyCode::Char('s') => self.picker.show_sources(&acc),
                    KeyCode::Up | KeyCode::Char('k') => self.picker.up(),
                    KeyCode::Down | KeyCode::Char('j') => self.picker.down(),
                    KeyCode::Right | KeyCode::Char('l') => {
                        self.picker.enter(&acc);
                    }
                    KeyCode::Left | KeyCode::Backspace | KeyCode::Char('h') => {
                        self.picker.back(&acc)
                    }
                    KeyCode::Char(' ') => self.picker.toggle(),
                    KeyCode::Char('a') => self.picker.toggle_all(),
                    KeyCode::Char('~') => {
                        if let Some(h) = files::home_dir() {
                            self.picker.go(h, &acc);
                        }
                    }
                    KeyCode::Char('f') | KeyCode::Tab => self.editing = true,
                    KeyCode::Enter => {
                        let on_dir = self.picker.selected().is_some_and(|e| e.is_dir);
                        if self.picker.marked.is_empty() && on_dir {
                            self.picker.enter(&acc);
                        } else {
                            self.start_import();
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn on_edit_key(&mut self, k: KeyEvent) {
        let field: &mut String = match self.tab {
            Tab::Chat => &mut self.chat_input,
            Tab::Search => &mut self.query,
            Tab::Import => &mut self.target,
            Tab::Browse => {
                self.editing = false;
                return;
            }
        };
        match k.code {
            KeyCode::Char('u') if k.modifiers.contains(KeyModifiers::CONTROL) => field.clear(),
            KeyCode::Char(c) => {
                if field.chars().count() < 2000 {
                    field.push(c);
                }
            }
            KeyCode::Backspace => {
                field.pop();
            }
            KeyCode::Esc | KeyCode::Tab => self.editing = false,
            KeyCode::Up | KeyCode::Down if self.tab == Tab::Chat => {
                self.editing = false;
                self.on_key(k);
            }
            KeyCode::Enter => match self.tab {
                Tab::Chat => self.send_chat(),
                Tab::Search => self.run_search(),
                Tab::Import => {
                    self.editing = false;
                    if !self.picker.marked.is_empty() {
                        self.start_import();
                    }
                }
                Tab::Browse => {}
            },
            _ => {}
        }
    }

    fn switch(&mut self, tab: Tab) {
        self.tab = tab;
        self.status = None;
        self.editing = match tab {
            Tab::Chat => true,
            Tab::Search => self.hits.is_empty() || self.query.is_empty(),
            Tab::Browse | Tab::Import => false,
        };
        if tab == Tab::Browse && self.folders.is_none() {
            self.load_folders();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_tree_from_names() {
        let all: Vec<String> = [
            "Board",
            "Drive Test/Groupt docs",
            "Drive Test/QA skill run",
            "Contracts",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let top = children(&all, "");
        assert_eq!(
            top.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
            ["Board", "Contracts", "Drive Test"]
        );
        assert!(top[2].has_children);
        assert!(!top[0].has_children);
        let inner = children(&all, "Drive Test");
        assert_eq!(inner.len(), 2);
        assert_eq!(inner[1].path, "Drive Test/QA skill run");
    }
}
