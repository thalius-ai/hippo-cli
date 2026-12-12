//! `hippo cli`: one full-screen app with four views: Chat, Search, Browse and Import.
//! The UI loop runs on a blocking thread; API and AI calls run as tokio tasks and
//! report back over a channel, so the screen never freezes.

mod files;
mod views;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use hippo_core::Client;
use hippo_core::ai::AiConfig;
use hippo_core::api::SearchRequest;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use serde_json::json;
use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::chat::{self, Exchange};
use crate::ingest::{self, Stage};
use crate::listing::{self, Kind, Listing};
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
    Listing(String, bool, Result<Listing, String>),
    Reading(String, bool, Result<(String, Option<String>), String>),
    ImportStage(usize, Stage),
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

pub struct Level {
    pub address: String,
    pub listing: Option<Result<Listing, String>>,
    pub sel: usize,
    pub loading_more: bool,
}

pub struct Reading {
    pub address: String,
    pub title: String,
    pub text: Option<Result<String, String>>,
    pub cursor: Option<String>,
    pub scroll: u16,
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
    pub levels: Vec<Level>,
    pub reading: Option<Reading>,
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
    let start = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
    let mut app = App {
        tab: Tab::Chat,
        editing: true,
        tick: 0,
        status: None,
        plan: Some(model::plan(&plan)),
        picker: Picker::new(start, &accepted),
        accepted,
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
        levels: Vec::new(),
        reading: None,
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

fn folder_of(address: &str) -> Option<String> {
    let f = address.trim_matches('/');
    (!f.is_empty()).then(|| f.to_string())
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
            Msg::Listing(address, more, r) => {
                if let Some(level) = self.levels.iter_mut().find(|l| l.address == address) {
                    level.loading_more = false;
                    match (more, r, level.listing.as_mut()) {
                        (true, Ok(next), Some(Ok(cur))) => {
                            cur.entries.extend(next.entries);
                            cur.more_cursor = next.more_cursor;
                        }
                        (_, r, _) => level.listing = Some(r),
                    }
                }
            }
            Msg::Reading(address, more, r) => {
                if let Some(rd) = self.reading.as_mut().filter(|rd| rd.address == address) {
                    match (more, r, rd.text.as_mut()) {
                        (true, Ok((t, c)), Some(Ok(cur))) => {
                            cur.push_str("\n\n");
                            cur.push_str(&t);
                            rd.cursor = c;
                        }
                        (_, Ok((t, c)), _) => {
                            rd.text = Some(Ok(t));
                            rd.cursor = c;
                        }
                        (_, Err(e), _) => rd.text = Some(Err(e)),
                    }
                }
            }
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
                            "{ok} of {} imported into {}",
                            self.imports.len(),
                            self.target
                        ),
                        false,
                    );
                    self.refresh_plan();
                    if let Some(l) = self
                        .levels
                        .iter_mut()
                        .find(|l| folder_of(&l.address).as_deref() == Some(self.target.as_str()))
                    {
                        l.listing = None;
                    }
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

    pub fn level(&self) -> Option<&Level> {
        self.levels.last()
    }

    pub fn selected_entry(&self) -> Option<&listing::Entry> {
        let l = self.level()?;
        match &l.listing {
            Some(Ok(list)) => list.entries.get(l.sel),
            _ => None,
        }
    }

    fn load_level(&self, address: &str, cursor: Option<String>) {
        let c = self.client.clone();
        let a = address.to_string();
        let more = cursor.is_some();
        self.spawn(async move {
            let mut args = json!({ "address": a });
            if let Some(cur) = cursor {
                args["cursor"] = json!(cur);
            }
            let r = c
                .mcp_call("open", args)
                .await
                .map(|t| listing::parse(&t))
                .map_err(|e| e.to_string());
            Msg::Listing(a, more, r)
        });
    }

    fn open_level(&mut self, address: String) {
        self.reading = None;
        self.levels.push(Level {
            address: address.clone(),
            listing: None,
            sel: 0,
            loading_more: false,
        });
        self.load_level(&address, None);
    }

    fn read(&mut self, address: String, title: String) {
        self.reading = Some(Reading {
            address: address.clone(),
            title,
            text: None,
            cursor: None,
            scroll: 0,
        });
        let c = self.client.clone();
        self.spawn(async move {
            let r = c
                .mcp_call("read", json!({ "address": address }))
                .await
                .map(|t| listing::read_text(&t))
                .map_err(|e| e.to_string());
            Msg::Reading(address, false, r)
        });
    }

    fn read_more(&mut self) {
        let Some(rd) = &self.reading else { return };
        let Some(cursor) = rd.cursor.clone() else {
            return;
        };
        let address = rd.address.clone();
        let c = self.client.clone();
        self.spawn(async move {
            let r = c
                .mcp_call("read", json!({ "address": address, "cursor": cursor }))
                .await
                .map(|t| listing::read_text(&t))
                .map_err(|e| e.to_string());
            Msg::Reading(address, true, r)
        });
    }

    fn browse_forward(&mut self) {
        let Some(e) = self.selected_entry().cloned() else {
            return;
        };
        match e.kind {
            Kind::Folder | Kind::Document => self.open_level(e.address),
            Kind::Section => self.read(e.address, e.title),
        }
    }

    fn browse_back(&mut self) {
        if self.reading.take().is_some() {
            return;
        }
        if self.levels.len() > 1 {
            self.levels.pop();
        }
    }

    fn browse_move(&mut self, down: bool) {
        let Some(level) = self.levels.last_mut() else {
            return;
        };
        let (n, cursor) = match &level.listing {
            Some(Ok(l)) => (l.entries.len(), l.more_cursor.clone()),
            _ => (0, None),
        };
        if down {
            if level.sel + 1 < n {
                level.sel += 1;
            } else if let (Some(c), false) = (cursor, level.loading_more) {
                level.loading_more = true;
                let a = level.address.clone();
                self.load_level(&a, Some(c));
            }
        } else {
            level.sel = level.sel.saturating_sub(1);
        }
    }

    /// The folder the Browse view is in (for "search / chat / import here").
    fn browse_folder(&self) -> Option<String> {
        let l = self.level()?;
        let is_doc = matches!(&l.listing, Some(Ok(list)) if list.is_document);
        let addr = if is_doc {
            listing::parent(&l.address)
        } else {
            l.address.clone()
        };
        match self.selected_entry() {
            Some(e) if e.kind == Kind::Folder && !is_doc => folder_of(&e.address),
            _ => folder_of(&addr),
        }
    }

    // ---------- Import ----------

    fn start_import(&mut self) {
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
        let files = match ingest::collect_files(&chosen, true) {
            Ok(f) => f,
            Err(e) => {
                self.say(e.to_string(), true);
                return;
            }
        };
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
                    if let Some(r) = self.reading.as_mut() {
                        r.scroll = r.scroll.saturating_sub(1);
                    } else {
                        self.browse_move(false);
                    }
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if let Some(r) = self.reading.as_mut() {
                        r.scroll = r.scroll.saturating_add(1);
                    } else {
                        self.browse_move(true);
                    }
                }
                KeyCode::PageUp => {
                    if let Some(r) = self.reading.as_mut() {
                        r.scroll = r.scroll.saturating_sub(15);
                    }
                }
                KeyCode::PageDown | KeyCode::Char(' ') => {
                    if let Some(r) = self.reading.as_mut() {
                        r.scroll = r.scroll.saturating_add(15);
                    }
                }
                KeyCode::Right | KeyCode::Enter | KeyCode::Char('l') => {
                    if self.reading.is_none() {
                        self.browse_forward();
                    }
                }
                KeyCode::Left | KeyCode::Backspace | KeyCode::Char('h') | KeyCode::Esc => {
                    self.browse_back()
                }
                KeyCode::Char('m') => self.read_more(),
                KeyCode::Char('r') => {
                    let target = match (self.level(), self.selected_entry()) {
                        (_, Some(e)) if e.kind != Kind::Folder => {
                            Some((e.address.clone(), e.title.clone()))
                        }
                        (Some(l), _) => match &l.listing {
                            Some(Ok(list)) if list.is_document => {
                                Some((l.address.clone(), list.title.clone()))
                            }
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some((a, t)) = target {
                        self.read(a, t);
                    }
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
                match k.code {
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
                        if let Some(h) = std::env::var_os("HOME") {
                            self.picker.go(PathBuf::from(h), &acc);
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
        if tab == Tab::Browse && self.levels.is_empty() {
            self.open_level("/".into());
        }
    }
}
