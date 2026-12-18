use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, List, ListItem, ListState, Paragraph, Wrap};

use super::files::home_short;
use super::{App, ChatState, Setup, Tab};
use crate::commands::wrap;
use crate::ingest::Stage;
use hippo_core::ai::{self, Provider};

const ACCENT: Color = Color::Magenta;
const SPIN: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

fn dim() -> Style {
    Style::new().fg(Color::DarkGray)
}
fn accent() -> Style {
    Style::new().fg(ACCENT)
}
fn bold() -> Style {
    Style::new().add_modifier(Modifier::BOLD)
}
fn spin(app: &App) -> String {
    SPIN[app.tick % 10].to_string()
}

fn panel(title: &str, focused: bool) -> Block<'static> {
    Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(if focused { accent() } else { dim() })
        .title(Span::styled(
            format!(" {title} "),
            if focused {
                accent().add_modifier(Modifier::BOLD)
            } else {
                bold()
            },
        ))
}

pub fn draw(f: &mut Frame, app: &App) {
    let [head, body, foot] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(5),
        Constraint::Length(1),
    ])
    .areas(f.area());
    header(f, head, app);
    match app.tab {
        Tab::Chat => chat(f, body, app),
        Tab::Search => search(f, body, app),
        Tab::Browse => browse(f, body, app),
        Tab::Import => import(f, body, app),
    }
    footer(f, foot, app);
}

fn header(f: &mut Frame, area: Rect, app: &App) {
    let bar = Style::new().bg(ACCENT).fg(Color::Black);
    let mut spans = vec![
        Span::styled(" hippo ", bar.add_modifier(Modifier::BOLD)),
        Span::styled(" ", bar),
    ];
    for (i, (tab, name)) in [
        (Tab::Chat, "Chat"),
        (Tab::Search, "Search"),
        (Tab::Browse, "Browse"),
        (Tab::Import, "Import"),
    ]
    .iter()
    .enumerate()
    {
        let label = format!(" {} {} ", i + 1, name);
        if app.tab == *tab {
            spans.push(Span::styled(
                label,
                Style::new()
                    .bg(Color::Reset)
                    .fg(ACCENT)
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            spans.push(Span::styled(label, bar));
        }
        spans.push(Span::styled(" ", bar));
    }
    let mut right = Vec::new();
    if let Some(p) = &app.plan {
        if let Some(w) = &p.workspace {
            right.push(w.clone());
        }
        if let Some(pl) = &p.plan {
            right.push(pl.clone());
        }
        if let Some(c) = &p.credits {
            right.push(format!("{c} credits"));
        }
    }
    let right = format!("{} ", right.join(" · "));
    let used: usize = spans.iter().map(|s| s.content.chars().count()).sum();
    let gap = (area.width as usize).saturating_sub(used + right.chars().count());
    spans.push(Span::styled(" ".repeat(gap), bar));
    spans.push(Span::styled(right, bar));
    f.render_widget(Line::from(spans), area);
}

fn footer(f: &mut Frame, area: Rect, app: &App) {
    if let Some((msg, err)) = &app.status {
        let style = if *err {
            Style::new().fg(Color::Red)
        } else {
            Style::new().fg(Color::Green)
        };
        f.render_widget(Line::from(Span::styled(format!(" {msg}"), style)), area);
        return;
    }
    let setup_keys: &[(&str, &str)] = match &app.setup {
        Some(Setup::Provider { .. }) => &[
            ("↑↓", "choose"),
            ("Enter", "next"),
            ("Esc", "cancel"),
            ("F1-F4", "views"),
            ("Ctrl+C", "quit"),
        ],
        Some(Setup::Vertex { .. }) => &[
            ("Tab", "next field"),
            ("Enter", "check"),
            ("Esc", "back"),
            ("Ctrl+C", "quit"),
        ],
        Some(Setup::Key { .. }) => &[
            ("Cmd+V / paste", "key"),
            ("Enter", "check"),
            ("Esc", "back"),
            ("Ctrl+U", "clear"),
            ("Ctrl+C", "quit"),
        ],
        Some(Setup::Model { .. }) => &[
            ("↑↓", "choose"),
            ("Enter", "use this model"),
            ("Esc", "back"),
            ("Ctrl+C", "quit"),
        ],
        _ => &[("Ctrl+C", "quit")],
    };
    let keys: &[(&str, &str)] = match (app.tab, app.editing) {
        (Tab::Chat, _) if app.setup.is_some() => setup_keys,
        (Tab::Chat, true) => &[
            ("Enter", "ask"),
            ("Esc", "stop typing"),
            ("Ctrl+N", "new chat"),
            ("F1-F4", "views"),
            ("Ctrl+C", "quit"),
        ],
        (Tab::Chat, false) => &[
            ("1-4", "views"),
            ("↑↓", "scroll"),
            ("Enter", "type"),
            ("x", "all folders"),
            ("a", "change AI"),
            ("Ctrl+N", "new chat"),
            ("q", "quit"),
        ],
        (Tab::Search, true) => &[
            ("Enter", "search"),
            ("Esc", "stop typing"),
            ("Ctrl+U", "clear"),
            ("F1-F4", "views"),
            ("Ctrl+C", "quit"),
        ],
        (Tab::Search, false) => &[
            ("1-4", "views"),
            ("↑↓", "results"),
            ("/", "new search"),
            ("Esc", "all folders"),
            ("q", "quit"),
        ],
        (Tab::Browse, _) => &[
            ("↑↓", "move"),
            ("→", "open"),
            ("←", "back"),
            ("c", "chat here"),
            ("s", "search here"),
            ("i", "import here"),
            ("r", "reload"),
            ("q", "quit"),
        ],
        (Tab::Import, true) => &[
            ("Enter", "done"),
            ("Esc", "stop typing"),
            ("F1-F4", "views"),
            ("Ctrl+C", "quit"),
        ],
        (Tab::Import, false) if !app.picking && app.import_done() => &[
            ("n", "import more"),
            ("c", "chat about them"),
            ("s", "search them"),
            ("1-4", "views"),
            ("q", "quit"),
        ],
        (Tab::Import, false) if !app.picking => &[("1-4", "views"), ("q", "quit")],
        (Tab::Import, false) => &[
            ("↑↓", "move"),
            ("→ ←", "in / out"),
            ("Space", "mark"),
            ("a", "mark all"),
            ("Enter", "import"),
            ("f", "folder"),
            ("~", "home"),
            ("q", "quit"),
        ],
    };
    let mut spans = vec![Span::raw(" ")];
    for (k, t) in keys {
        spans.push(Span::styled(*k, accent()));
        spans.push(Span::styled(format!(" {t}   "), dim()));
    }
    f.render_widget(Line::from(spans), area);
}

fn input_line(value: &str, active: bool, placeholder: &str) -> Line<'static> {
    let mut spans = vec![Span::styled("› ", accent())];
    if value.is_empty() && !active {
        spans.push(Span::styled(placeholder.to_string(), dim()));
    } else {
        spans.push(Span::raw(value.to_string()));
        if active {
            spans.push(Span::styled(
                " ",
                Style::new().add_modifier(Modifier::REVERSED),
            ));
        }
    }
    Line::from(spans)
}

/// Colours [S1]-style citations in a line of answer text.
fn cited(line: &str) -> Line<'static> {
    let mut spans = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find("[S") {
        let end = rest[start..].find(']').map(|e| start + e + 1);
        match end {
            Some(end)
                if rest[start + 2..end - 1]
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == ',' || c == ' ' || c == 'S') =>
            {
                spans.push(Span::raw(rest[..start].to_string()));
                spans.push(Span::styled(rest[start..end].to_string(), accent()));
                rest = &rest[end..];
            }
            _ => {
                spans.push(Span::raw(rest[..start + 2].to_string()));
                rest = &rest[start + 2..];
            }
        }
    }
    spans.push(Span::raw(rest.to_string()));
    Line::from(spans)
}

fn setup(f: &mut Frame, area: Rect, app: &App, step: &Setup) {
    let mut lines: Vec<Line> = Vec::new();
    let title;
    match step {
        Setup::Provider { sel } => {
            title = "Choose the AI that writes the answers".to_string();
            lines.push(Line::from(Span::styled(
                "Hippocampus finds the extracts in your documents; this AI writes the answer from them.",
                dim(),
            )));
            lines.push(Line::raw(""));
            for (i, p) in Provider::ALL.iter().enumerate() {
                let about = match p {
                    Provider::Anthropic => "Claude · needs an Anthropic API key",
                    Provider::Gemini => "Google · needs a Gemini API key",
                    Provider::Openai => "ChatGPT models · needs an OpenAI API key",
                    Provider::Ollama => "runs on your computer · no key, nothing leaves it",
                    Provider::Vertex => {
                        "Claude or Gemini in your Google Cloud project · uses your gcloud sign-in"
                    }
                };
                let found = if ai::env_key(*p).is_some() {
                    "  · key found on this computer"
                } else {
                    ""
                };
                let selected = i == *sel;
                let marker = if selected { "▌ " } else { "  " };
                let style = if selected {
                    accent().add_modifier(Modifier::BOLD)
                } else {
                    bold()
                };
                lines.push(Line::from(vec![
                    Span::styled(marker, accent()),
                    Span::styled(format!("{}  {}", i + 1, p.label()), style),
                ]));
                lines.push(Line::from(vec![
                    Span::raw("     "),
                    Span::styled(about, dim()),
                    Span::styled(found, Style::new().fg(Color::Green)),
                ]));
            }
        }
        Setup::Key {
            provider,
            input,
            error,
        } => {
            title = format!("{} key", provider.label());
            lines.push(Line::raw(format!(
                "Paste your {} API key and press Enter.",
                provider.label()
            )));
            lines.push(Line::from(Span::styled(
                format!("Get one at {}", ai::key_page(*provider)),
                dim(),
            )));
            lines.push(Line::raw(""));
            let shown = if input.is_empty() {
                String::new()
            } else {
                let tail: String = input
                    .chars()
                    .rev()
                    .take(4)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                format!(
                    "{}{}",
                    "•".repeat(input.chars().count().saturating_sub(4).min(40)),
                    tail
                )
            };
            lines.push(Line::from(vec![
                Span::styled("› ", accent()),
                Span::raw(shown),
                Span::styled(" ", Style::new().add_modifier(Modifier::REVERSED)),
            ]));
            if input.is_empty() && ai::env_key(*provider).is_some() {
                lines.push(Line::from(Span::styled(
                    "A key is already set on this computer: press Enter to use it.",
                    Style::new().fg(Color::Green),
                )));
            }
            if let Some(e) = error {
                lines.push(Line::raw(""));
                for l in wrap(e, area.width.saturating_sub(4) as usize) {
                    lines.push(Line::from(Span::styled(l, Style::new().fg(Color::Red))));
                }
            }
            lines.push(Line::raw(""));
            lines.push(Line::from(Span::styled(
                "The key is kept in the macOS Keychain (or a file only you can read on Linux and Windows) and sent only to the provider.",
                dim(),
            )));
        }
        Setup::Vertex {
            project,
            region,
            field,
            error,
        } => {
            title = "Google Cloud Vertex AI".into();
            lines.push(Line::raw(
                "Answers come from Claude or Gemini in your Google Cloud project.",
            ));
            lines.push(Line::from(Span::styled(
                "Sign-in comes from gcloud: run `gcloud auth application-default login` once if you have not.",
                dim(),
            )));
            lines.push(Line::raw(""));
            for (i, (label, value)) in [("Project", project), ("Region ", region)]
                .into_iter()
                .enumerate()
            {
                let active = i == *field;
                let mut spans = vec![
                    Span::styled(format!("{label}  "), dim()),
                    Span::styled("› ", accent()),
                    Span::raw(value.clone()),
                ];
                if active {
                    spans.push(Span::styled(
                        " ",
                        Style::new().add_modifier(Modifier::REVERSED),
                    ));
                }
                lines.push(Line::from(spans));
            }
            lines.push(Line::raw(""));
            lines.push(Line::from(Span::styled(
                "Region: global (best), us or eu; Claude 5 models need one of these. Enable Claude models in the project's Model Garden first.",
                dim(),
            )));
            if let Some(e) = error {
                lines.push(Line::raw(""));
                for l in wrap(e, area.width.saturating_sub(4) as usize) {
                    lines.push(Line::from(Span::styled(l, Style::new().fg(Color::Red))));
                }
            }
        }
        Setup::Checking { provider, .. } => {
            title = provider.label().to_string();
            lines.push(Line::from(vec![
                Span::styled(spin(app), accent()),
                Span::raw(match provider {
                    Provider::Vertex => " Checking the Google Cloud sign-in and listing models…",
                    Provider::Ollama => " Asking Ollama for its models…",
                    _ => " Checking the key and listing models…",
                }),
            ]));
        }
        Setup::Model {
            provider,
            models,
            sel,
            ..
        } => {
            title = format!("{} · model", provider.label());
            lines.push(Line::from(Span::styled(
                "Choose the model. The first one is a good default.",
                dim(),
            )));
            lines.push(Line::raw(""));
            let height = area.height.saturating_sub(6) as usize;
            let start = sel.saturating_sub(height.saturating_sub(1));
            for (i, m) in models.iter().enumerate().skip(start).take(height) {
                let selected = i == *sel;
                lines.push(Line::from(vec![
                    Span::styled(if selected { "▌ " } else { "  " }, accent()),
                    Span::styled(
                        m.clone(),
                        if selected {
                            accent().add_modifier(Modifier::BOLD)
                        } else {
                            Style::new()
                        },
                    ),
                ]));
            }
        }
        Setup::Saving => {
            title = "Saving".into();
            lines.push(Line::from(vec![
                Span::styled(spin(app), accent()),
                Span::raw(" Saving…"),
            ]));
        }
    }
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(panel(&title, true)),
        area,
    );
}

fn chat(f: &mut Frame, area: Rect, app: &App) {
    if let Some(step) = &app.setup {
        return setup(f, area, app, step);
    }
    let [top, input] = Layout::vertical([Constraint::Min(3), Constraint::Length(3)]).areas(area);
    let width = top.width.saturating_sub(4).max(20) as usize;
    let mut lines: Vec<Line> = Vec::new();
    let who = match &app.ai {
        Ok(c) => {
            if c.model.is_empty() {
                c.provider.label().to_string()
            } else {
                c.model.clone()
            }
        }
        Err(_) => "AI".into(),
    };
    if app.chat.is_empty() {
        match &app.ai {
            Ok(c) => {
                for l in wrap(
                    &format!(
                        "Ask about your documents. Hippocampus finds the extracts (one search per question); {} writes the answer with sources.",
                        if c.model.is_empty() {
                            c.provider.label().to_string()
                        } else {
                            format!("{} ({})", c.model, c.provider.label())
                        }
                    ),
                    width,
                ) {
                    lines.push(Line::from(Span::styled(l, dim())));
                }
            }
            Err(e) => {
                lines.push(Line::from(Span::styled(
                    "Chat needs an AI to write the answers.",
                    bold(),
                )));
                for l in wrap(e, width) {
                    lines.push(Line::from(Span::styled(l, dim())));
                }
                lines.push(Line::raw(""));
                lines.push(Line::from(Span::styled(
                    "Press a to choose Anthropic, Gemini, OpenAI, Vertex AI or Ollama.",
                    dim(),
                )));
            }
        }
    }
    for item in &app.chat {
        if !lines.is_empty() {
            lines.push(Line::raw(""));
        }
        lines.push(Line::from(Span::styled(
            "You",
            accent().add_modifier(Modifier::BOLD),
        )));
        for l in wrap(&item.question, width) {
            lines.push(Line::raw(l));
        }
        lines.push(Line::raw(""));
        lines.push(Line::from(vec![
            Span::styled(
                "Hippocampus",
                Style::new().fg(Color::Green).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!(" · {who}"), dim()),
        ]));
        match &item.state {
            ChatState::Searching => lines.push(Line::from(Span::styled(
                format!("{} Searching…", spin(app)),
                dim(),
            ))),
            ChatState::Writing if item.answer.is_empty() => lines.push(Line::from(Span::styled(
                format!("{} Writing from {} extracts…", spin(app), item.hits.len()),
                dim(),
            ))),
            _ => {}
        }
        for para in item.answer.split('\n') {
            if para.trim().is_empty() {
                lines.push(Line::raw(""));
                continue;
            }
            let indent = para.len() - para.trim_start().len();
            for (j, l) in wrap(para.trim_start(), width.saturating_sub(indent))
                .into_iter()
                .enumerate()
            {
                let body = para.trim_start();
                let hang =
                    if body.starts_with("- ") || body.starts_with("* ") || body.starts_with("• ")
                    {
                        2
                    } else {
                        0
                    };
                let _ = body;
                let pad = if j == 0 {
                    " ".repeat(indent)
                } else {
                    " ".repeat(indent + hang)
                };
                lines.push(cited(&format!("{pad}{l}")));
            }
        }
        if let ChatState::Failed(e) = &item.state {
            for l in wrap(e, width) {
                lines.push(Line::from(Span::styled(l, Style::new().fg(Color::Red))));
            }
            lines.push(Line::from(Span::styled(
                "Press Esc, then a, to change the AI or its key.",
                dim(),
            )));
        }
        if matches!(item.state, ChatState::Done | ChatState::Writing)
            && !item.hits.is_empty()
            && !item.answer.is_empty()
        {
            lines.push(Line::raw(""));
            lines.push(Line::from(Span::styled("Sources", dim())));
            for (i, h) in item.hits.iter().enumerate() {
                let text = format!("{}  {}", h.title, h.place());
                for (j, l) in wrap(&text, width.saturating_sub(6)).into_iter().enumerate() {
                    if j == 0 {
                        lines.push(Line::from(vec![
                            Span::styled(format!("[S{}] ", i + 1), accent()),
                            Span::raw(l),
                        ]));
                    } else {
                        lines.push(Line::from(Span::styled(format!("     {l}"), dim())));
                    }
                }
            }
        }
    }
    let height = top.height.saturating_sub(2) as usize;
    let bottom = lines.len().saturating_sub(height);
    let offset = bottom.saturating_sub(app.chat_scroll as usize);
    let title = match &app.chat_scope {
        Some(f) => format!("Chat · in {f}"),
        None => "Chat · all folders".into(),
    };
    f.render_widget(
        Paragraph::new(lines)
            .scroll((offset as u16, 0))
            .block(panel(&title, !app.editing)),
        top,
    );
    f.render_widget(
        Paragraph::new(input_line(
            &app.chat_input,
            app.editing,
            "Ask a question, in any language",
        ))
        .block(panel("Ask", app.editing)),
        input,
    );
}

fn search(f: &mut Frame, area: Rect, app: &App) {
    let [top, rest] = Layout::vertical([Constraint::Length(3), Constraint::Min(3)]).areas(area);
    let title = match &app.filter {
        Some(fo) => format!("Search in {fo}"),
        None => "Search all folders".to_string(),
    };
    f.render_widget(
        Paragraph::new(input_line(
            &app.query,
            app.editing,
            "Type what you are looking for, in any language",
        ))
        .block(panel(&title, app.editing)),
        top,
    );
    if app.searching {
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(spin(app), accent()),
                Span::raw(" Searching…"),
            ]))
            .block(panel("Results", false)),
            rest,
        );
        return;
    }
    if app.hits.is_empty() {
        let text = if app.searched {
            "Nothing found. Try other words, or press Esc to search all folders."
        } else {
            "Press Enter to search. Each search uses credits; browsing and importing do not."
        };
        f.render_widget(
            Paragraph::new(Span::styled(text, dim()))
                .wrap(Wrap { trim: true })
                .block(panel("Results", false)),
            rest,
        );
        return;
    }
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(40), Constraint::Percentage(60)]).areas(rest);
    let items: Vec<ListItem> = app
        .hits
        .iter()
        .enumerate()
        .map(|(i, h)| {
            ListItem::new(vec![
                Line::from(vec![
                    Span::styled(format!("[S{}] ", i + 1), accent()),
                    Span::styled(h.title.clone(), bold()),
                ]),
                Line::from(Span::styled(format!("     {}", h.place()), dim())),
            ])
        })
        .collect();
    let mut state = ListState::default().with_selected(Some(app.hit_sel));
    let list = List::new(items)
        .block(panel(&format!("{} extracts", app.hits.len()), !app.editing))
        .highlight_style(
            Style::new()
                .bg(Color::Indexed(236))
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▌");
    f.render_stateful_widget(list, left, &mut state);
    if let Some(h) = app.hits.get(app.hit_sel) {
        let mut lines = vec![
            Line::from(Span::styled(h.title.clone(), bold())),
            Line::from(Span::styled(h.place(), dim())),
            Line::raw(""),
        ];
        lines.push(Line::raw(
            h.text.split_whitespace().collect::<Vec<_>>().join(" "),
        ));
        if let Some(l) = &h.link {
            lines.push(Line::raw(""));
            lines.push(Line::from(Span::styled(
                l.clone(),
                accent().add_modifier(Modifier::UNDERLINED),
            )));
        }
        f.render_widget(
            Paragraph::new(lines)
                .wrap(Wrap { trim: false })
                .block(panel("Extract", false)),
            right,
        );
    }
}

fn browse(f: &mut Frame, area: Rect, app: &App) {
    let [crumb, rest] = Layout::vertical([Constraint::Length(1), Constraint::Min(3)]).areas(area);
    let mut crumbs = vec![Span::styled(" ", dim())];
    for (i, part) in std::iter::once("Top")
        .chain(app.browse_path.split('/').filter(|p| !p.is_empty()))
        .enumerate()
    {
        if i > 0 {
            crumbs.push(Span::styled(" › ", dim()));
        }
        crumbs.push(Span::styled(
            part.to_string(),
            if i == 0 { dim() } else { bold() },
        ));
    }
    f.render_widget(Line::from(crumbs), crumb);

    let [left, right] =
        Layout::horizontal([Constraint::Percentage(40), Constraint::Percentage(60)]).areas(rest);
    let title = app
        .browse_path
        .rsplit('/')
        .next()
        .filter(|t| !t.is_empty())
        .unwrap_or("Folders")
        .to_string();
    match &app.folders {
        None => f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(spin(app), accent()),
                Span::raw(" Loading folders…"),
            ]))
            .block(panel(&title, true)),
            left,
        ),
        Some(Err(e)) => f.render_widget(
            Paragraph::new(e.clone())
                .style(Style::new().fg(Color::Red))
                .wrap(Wrap { trim: true })
                .block(panel(&title, true)),
            left,
        ),
        Some(Ok(_)) => {
            let rows = app.rows();
            let mut items: Vec<ListItem> = rows
                .iter()
                .map(|r| {
                    ListItem::new(Line::from(vec![
                        Span::styled(if r.has_children { "▸ " } else { "  " }, accent()),
                        Span::styled(r.name.clone(), bold()),
                    ]))
                })
                .collect();
            if items.is_empty() {
                items.push(ListItem::new(Span::styled(
                    "  No folders yet. Press 4 to import files.",
                    dim(),
                )));
            }
            let mut state = ListState::default().with_selected(Some(app.browse_sel));
            f.render_stateful_widget(
                List::new(items)
                    .block(panel(&title, true))
                    .highlight_style(
                        Style::new()
                            .bg(Color::Indexed(236))
                            .add_modifier(Modifier::BOLD),
                    )
                    .highlight_symbol("▌"),
                left,
                &mut state,
            );
        }
    }

    let Some(row) = app.selected_row() else {
        f.render_widget(panel("About", false), right);
        return;
    };
    let mut lines: Vec<Line> = Vec::new();
    match app.summaries.get(&row.path) {
        Some(Ok(t)) if t.is_empty() => lines.push(Line::from(vec![
            Span::styled(spin(app), accent()),
            Span::raw(" Reading the summary…"),
        ])),
        Some(Ok(t)) => {
            for l in t.lines() {
                let style = if l.starts_with("Questions it answers") {
                    dim()
                } else {
                    Style::new()
                };
                lines.push(Line::from(Span::styled(l.to_string(), style)));
            }
        }
        Some(Err(e)) => lines.push(Line::from(Span::styled(
            e.clone(),
            Style::new().fg(Color::Red),
        ))),
        None if !app.is_real_folder(&row.path) => lines.push(Line::from(Span::styled(
            "A group of folders. Press → to open it.",
            dim(),
        ))),
        None => {}
    }
    lines.push(Line::raw(""));
    let hint = if row.has_children {
        "→ open · c chat about it · s search it · i import into it"
    } else {
        "c chat about it · s search it · i import into it"
    };
    lines.push(Line::from(Span::styled(hint, dim())));
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(panel(&row.name, false)),
        right,
    );
}

fn import(f: &mut Frame, area: Rect, app: &App) {
    let [form, main] = Layout::vertical([Constraint::Length(3), Constraint::Min(3)]).areas(area);
    f.render_widget(
        Paragraph::new(input_line(
            &app.target,
            app.editing,
            "Hippocampus folder, e.g. Contracts (press f to type; new names are created)",
        ))
        .block(panel("Import into", app.editing)),
        form,
    );
    if app.picking {
        let p = &app.picker;
        let w = main.width.saturating_sub(10) as usize;
        let mut items: Vec<ListItem> = p
            .entries
            .iter()
            .map(|e| {
                let marked = p.marked.contains(&e.path);
                let mark = if !e.accepted {
                    "   "
                } else if marked {
                    "[x]"
                } else {
                    "[ ]"
                };
                let name: String = format!("{}{}", e.name, if e.is_dir { "/" } else { "" })
                    .chars()
                    .take(w)
                    .collect();
                let style = if !e.accepted {
                    dim()
                } else if e.is_dir {
                    accent().add_modifier(Modifier::BOLD)
                } else if marked {
                    Style::new().fg(Color::Green)
                } else {
                    Style::new()
                };
                ListItem::new(Line::from(vec![
                    Span::styled(
                        format!("{mark} "),
                        if marked {
                            Style::new().fg(Color::Green)
                        } else {
                            dim()
                        },
                    ),
                    Span::styled(name, style),
                ]))
            })
            .collect();
        if let Some(e) = &p.error {
            items = vec![ListItem::new(Span::styled(
                e.clone(),
                Style::new().fg(Color::Red),
            ))];
        } else if items.is_empty() {
            items.push(ListItem::new(Span::styled("    (empty folder)", dim())));
        }
        let title = if p.marked.is_empty() {
            format!(
                "{} · Space marks files or folders, Enter imports",
                home_short(&p.dir)
            )
        } else {
            format!(
                "{} · {} marked · Enter imports",
                home_short(&p.dir),
                p.marked.len()
            )
        };
        let mut state = ListState::default().with_selected(Some(p.sel));
        f.render_stateful_widget(
            List::new(items)
                .block(panel(&title, !app.editing))
                .highlight_style(
                    Style::new()
                        .bg(Color::Indexed(236))
                        .add_modifier(Modifier::BOLD),
                )
                .highlight_symbol("▌"),
            main,
            &mut state,
        );
        return;
    }
    let width = app
        .imports
        .iter()
        .map(|i| i.name.chars().count())
        .max()
        .unwrap_or(10)
        .min(48);
    let items: Vec<ListItem> = app
        .imports
        .iter()
        .map(|i| {
            let (mark, style) = match &i.stage {
                Stage::Done => ("✔".to_string(), Style::new().fg(Color::Green)),
                Stage::Failed(_) => ("✖".to_string(), Style::new().fg(Color::Red)),
                Stage::Queued => ("·".to_string(), dim()),
                _ => (spin(app), accent()),
            };
            let name: String = i.name.chars().take(width).collect();
            let pad = " ".repeat(width - name.chars().count() + 2);
            ListItem::new(Line::from(vec![
                Span::styled(format!("{mark} "), style),
                Span::raw(name),
                Span::raw(pad),
                Span::styled(i.stage.label(), style),
            ]))
        })
        .collect();
    let done = app
        .imports
        .iter()
        .filter(|i| i.stage == Stage::Done)
        .count();
    f.render_widget(
        List::new(items).block(panel(
            &format!(
                "Progress · {done}/{} into {}",
                app.imports.len(),
                app.target
            ),
            false,
        )),
        main,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn citations_are_split_out() {
        let l = cited("Ninety days [S1], or three months [S2].");
        let texts: Vec<String> = l.spans.iter().map(|s| s.content.to_string()).collect();
        assert!(texts.contains(&"[S1]".to_string()));
        assert!(texts.contains(&"[S2]".to_string()));
        assert_eq!(cited("a [Sx b").spans.len(), 2);
    }
}
