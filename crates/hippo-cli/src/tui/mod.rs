//! `hippo cli`: one full-screen app with three views (Search, Browse, Import).
//! The UI loop runs on a blocking thread; API calls run as tokio tasks and
//! report back over a channel, so the screen never freezes.

mod views;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use hippo_core::Client;
use hippo_core::api::SearchRequest;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::ingest::{self, Stage};
use crate::model::{self, Folder, Hit, Plan};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Search,
    Browse,
    Import,
}

pub enum Msg {
    Plan(Result<Plan, String>),
    Folders(Result<Vec<Folder>, String>),
    Summary(String, Result<String, String>),
    Hits(u64, Result<Vec<Hit>, String>),
    ImportStage(usize, Stage),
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
    // Search
    pub query: String,
    pub filter: Option<String>,
    pub hits: Vec<Hit>,
    pub hit_sel: usize,
    pub searching: bool,
    pub searched: bool,
    seq: u64,
    // Browse
    pub folders: Option<Result<Vec<Folder>, String>>,
    pub folder_sel: usize,
    pub summaries: HashMap<String, Result<String, String>>,
    // Import
    pub path: String,
    pub target: String,
    pub field: usize,
    pub imports: Vec<ImportItem>,
    quit: bool,
    client: Arc<Client>,
    rt: Handle,
    tx: UnboundedSender<Msg>,
}

pub async fn run(client: Client) -> anyhow::Result<()> {
    // Fail early, before the screen switches, if nobody is signed in.
    let plan = client.entitlement().await?;
    let (tx, rx) = unbounded_channel();
    let mut app = App::new(Arc::new(client), Handle::current(), tx);
    app.plan = Some(model::plan(&plan));
    app.accepted = model::accepted_types(&plan);
    app.load_folders();
    tokio::task::spawn_blocking(move || app.ui_loop(rx)).await??;
    Ok(())
}

impl App {
    fn new(client: Arc<Client>, rt: Handle, tx: UnboundedSender<Msg>) -> Self {
        Self {
            tab: Tab::Search,
            editing: true,
            tick: 0,
            status: None,
            plan: None,
            accepted: Vec::new(),
            query: String::new(),
            filter: None,
            hits: Vec::new(),
            hit_sel: 0,
            searching: false,
            searched: false,
            seq: 0,
            folders: None,
            folder_sel: 0,
            summaries: HashMap::new(),
            path: String::new(),
            target: String::new(),
            field: 0,
            imports: Vec::new(),
            quit: false,
            client,
            rt,
            tx,
        }
    }

    fn ui_loop(&mut self, mut rx: UnboundedReceiver<Msg>) -> anyhow::Result<()> {
        let mut terminal = ratatui::init();
        let result = (|| -> anyhow::Result<()> {
            while !self.quit {
                while let Ok(msg) = rx.try_recv() {
                    self.apply(msg);
                }
                terminal.draw(|f| views::draw(f, self))?;
                if event::poll(Duration::from_millis(100))? {
                    if let Event::Key(k) = event::read()? {
                        if k.kind == KeyEventKind::Press {
                            self.on_key(k);
                        }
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

    fn apply(&mut self, msg: Msg) {
        match msg {
            Msg::Plan(Ok(p)) => self.plan = Some(p),
            Msg::Plan(Err(_)) => {}
            Msg::Folders(r) => {
                if let Err(e) = &r {
                    self.say(e.clone(), true);
                }
                self.folders = Some(r);
                self.folder_sel = 0;
                self.load_summary();
            }
            Msg::Summary(name, r) => {
                self.summaries.insert(name, r);
            }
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
            Msg::ImportStage(i, stage) => {
                if let Some(item) = self.imports.get_mut(i) {
                    item.stage = stage;
                }
                if !self.imports.is_empty() && self.imports.iter().all(|i| i.stage.finished()) {
                    let ok = self
                        .imports
                        .iter()
                        .filter(|i| i.stage == Stage::Done)
                        .count();
                    self.say(
                        format!(
                            "{ok} of {} imported into {} · a search them",
                            self.imports.len(),
                            self.target
                        ),
                        false,
                    );
                    self.refresh_plan();
                    self.load_folders();
                }
            }
        }
    }

    pub fn say(&mut self, text: String, error: bool) {
        self.status = Some((text, error));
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

    fn load_folders(&self) {
        let c = self.client.clone();
        self.spawn(async move {
            Msg::Folders(
                c.folders()
                    .await
                    .map(|v| model::folders(&v))
                    .map_err(|e| e.to_string()),
            )
        });
    }

    pub fn selected_folder(&self) -> Option<&Folder> {
        match &self.folders {
            Some(Ok(list)) => list.get(self.folder_sel),
            _ => None,
        }
    }

    fn load_summary(&mut self) {
        let Some(name) = self.selected_folder().map(|f| f.name.clone()) else {
            return;
        };
        if self.summaries.contains_key(&name) {
            return;
        }
        self.summaries.insert(name.clone(), Ok(String::new()));
        let c = self.client.clone();
        self.spawn(async move {
            let r = c
                .folder_summary(&name)
                .await
                .map(|v| model::folder_summary(&v))
                .map_err(|e| e.to_string());
            Msg::Summary(name, r)
        });
    }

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

    fn start_import(&mut self) {
        if self.imports.iter().any(|i| !i.stage.finished()) {
            self.say("An import is still running.".into(), true);
            return;
        }
        let folder = self.target.trim().to_string();
        if folder.is_empty() {
            self.field = 1;
            self.say("Name the folder to import into.".into(), true);
            return;
        }
        let files = match ingest::collect_files(&[expand_home(self.path.trim())], true) {
            Ok(f)
                if f.iter()
                    .all(|x| ingest::refuse_type(x, &self.accepted).is_some()) =>
            {
                self.field = 0;
                self.say(
                    format!(
                        "No file of an accepted type ({}).",
                        self.accepted.join(", ")
                    ),
                    true,
                );
                return;
            }
            Ok(f) => f,
            Err(e) => {
                self.field = 0;
                self.say(e.to_string(), true);
                return;
            }
        };
        self.editing = false;
        self.status = None;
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
                let _ = tx.send(Msg::ImportStage(i, Stage::Uploading));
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
            let mut open: Vec<_> = jobs;
            let started = std::time::Instant::now();
            while !open.is_empty() && started.elapsed() < Duration::from_secs(1800) {
                tokio::time::sleep(Duration::from_secs(3)).await;
                let mut still = Vec::new();
                for (i, id) in open {
                    let st = ingest::check(&c, &id).await;
                    let fin = st.finished();
                    let _ = tx.send(Msg::ImportStage(i, st));
                    if !fin {
                        still.push((i, id));
                    }
                }
                open = still;
            }
        });
    }

    // ---------- keys ----------

    fn on_key(&mut self, k: KeyEvent) {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && matches!(k.code, KeyCode::Char('c') | KeyCode::Char('q')) {
            self.quit = true;
            return;
        }
        match k.code {
            KeyCode::F(1) => return self.switch(Tab::Search),
            KeyCode::F(2) => return self.switch(Tab::Browse),
            KeyCode::F(3) => return self.switch(Tab::Import),
            _ => {}
        }
        if self.editing {
            return self.on_edit_key(k);
        }
        match k.code {
            KeyCode::Char('1') => return self.switch(Tab::Search),
            KeyCode::Char('2') => return self.switch(Tab::Browse),
            KeyCode::Char('3') => return self.switch(Tab::Import),
            KeyCode::Char('q') => {
                self.quit = true;
                return;
            }
            _ => {}
        }
        match self.tab {
            Tab::Search => match k.code {
                KeyCode::Up | KeyCode::Char('k') => self.hit_sel = self.hit_sel.saturating_sub(1),
                KeyCode::Down | KeyCode::Char('j') => {
                    self.hit_sel = (self.hit_sel + 1).min(self.hits.len().saturating_sub(1))
                }
                KeyCode::Char('/') | KeyCode::Char('e') | KeyCode::Enter | KeyCode::Tab => {
                    self.editing = true
                }
                KeyCode::Esc => self.filter = None,
                _ => {}
            },
            Tab::Browse => {
                let n = match &self.folders {
                    Some(Ok(l)) => l.len(),
                    _ => 0,
                };
                match k.code {
                    KeyCode::Up | KeyCode::Char('k') => {
                        self.folder_sel = self.folder_sel.saturating_sub(1);
                        self.load_summary();
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        self.folder_sel = (self.folder_sel + 1).min(n.saturating_sub(1));
                        self.load_summary();
                    }
                    KeyCode::Enter | KeyCode::Char('s') => {
                        if let Some(f) = self.selected_folder().map(|f| f.name.clone()) {
                            self.filter = Some(f);
                            self.switch(Tab::Search);
                        }
                    }
                    KeyCode::Char('i') => {
                        if let Some(f) = self.selected_folder().map(|f| f.name.clone()) {
                            self.target = f;
                        }
                        self.field = 0;
                        self.switch(Tab::Import);
                    }
                    KeyCode::Char('r') => {
                        self.summaries.clear();
                        self.load_folders();
                    }
                    _ => {}
                }
            }
            Tab::Import => match k.code {
                KeyCode::Enter | KeyCode::Tab | KeyCode::Char('e') => self.editing = true,
                KeyCode::Char('a')
                    if !self.imports.is_empty()
                        && self.imports.iter().all(|i| i.stage.finished()) =>
                {
                    self.filter = Some(self.target.clone());
                    self.switch(Tab::Search);
                }
                _ => {}
            },
        }
    }

    fn on_edit_key(&mut self, k: KeyEvent) {
        let field: &mut String = match self.tab {
            Tab::Search => &mut self.query,
            Tab::Import if self.field == 0 => &mut self.path,
            Tab::Import => &mut self.target,
            Tab::Browse => {
                self.editing = false;
                return;
            }
        };
        match k.code {
            KeyCode::Char('u') if k.modifiers.contains(KeyModifiers::CONTROL) => field.clear(),
            KeyCode::Char(c) => {
                if field.chars().count() < 1000 {
                    field.push(c);
                }
            }
            KeyCode::Backspace => {
                field.pop();
            }
            KeyCode::Esc => self.editing = false,
            KeyCode::Tab | KeyCode::BackTab if self.tab == Tab::Import => {
                self.field = 1 - self.field
            }
            KeyCode::Tab if self.tab == Tab::Search => self.editing = false,
            KeyCode::Enter => match self.tab {
                Tab::Search => self.run_search(),
                Tab::Import if self.field == 0 => self.field = 1,
                Tab::Import => self.start_import(),
                Tab::Browse => {}
            },
            _ => {}
        }
    }

    fn switch(&mut self, tab: Tab) {
        self.tab = tab;
        self.status = None;
        self.editing = match tab {
            Tab::Search => self.hits.is_empty() || self.query.is_empty(),
            Tab::Browse => false,
            Tab::Import => self.imports.iter().all(|i| i.stage.finished()),
        };
        if tab == Tab::Browse {
            self.load_summary();
        }
    }
}

fn expand_home(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(p)
}
