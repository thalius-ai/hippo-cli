use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, List, ListItem, ListState, Paragraph, Wrap};

use super::{App, Tab};
use crate::ingest::Stage;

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
    let keys: &[(&str, &str)] = match (app.tab, app.editing) {
        (Tab::Search, true) => &[
            ("Enter", "search"),
            ("Esc", "stop typing"),
            ("Ctrl+U", "clear"),
            ("F1-F3", "views"),
            ("Ctrl+C", "quit"),
        ],
        (Tab::Search, false) => &[
            ("1-3", "views"),
            ("↑↓", "results"),
            ("/", "new search"),
            ("Esc", "all folders"),
            ("q", "quit"),
        ],
        (Tab::Browse, _) => &[
            ("1-3", "views"),
            ("↑↓", "folders"),
            ("Enter", "search here"),
            ("i", "import here"),
            ("r", "reload"),
            ("q", "quit"),
        ],
        (Tab::Import, true) => &[
            ("Tab", "next field"),
            ("Enter", "next / start"),
            ("Esc", "stop typing"),
            ("F1-F3", "views"),
            ("Ctrl+C", "quit"),
        ],
        (Tab::Import, false) => &[
            ("1-3", "views"),
            ("e", "edit"),
            ("a", "search them"),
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

fn search(f: &mut Frame, area: Rect, app: &App) {
    let [top, rest] = Layout::vertical([Constraint::Length(3), Constraint::Min(3)]).areas(area);
    let title = match &app.filter {
        Some(fo) => format!("Search in {fo}"),
        None => "Search all folders".to_string(),
    };
    let input = Paragraph::new(input_line(
        &app.query,
        app.editing,
        "Type what you are looking for, in any language",
    ))
    .block(panel(&title, app.editing));
    f.render_widget(input, top);

    if app.searching {
        let p = Paragraph::new(Line::from(vec![
            Span::styled(SPIN[app.tick % 10].to_string(), accent()),
            Span::raw(" Searching…"),
        ]))
        .block(panel("Results", false));
        f.render_widget(p, rest);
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
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(35), Constraint::Percentage(65)]).areas(area);
    match &app.folders {
        None => f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(SPIN[app.tick % 10].to_string(), accent()),
                Span::raw(" Loading folders…"),
            ]))
            .block(panel("Folders", true)),
            left,
        ),
        Some(Err(e)) => f.render_widget(
            Paragraph::new(e.clone())
                .wrap(Wrap { trim: true })
                .block(panel("Folders", true)),
            left,
        ),
        Some(Ok(list)) if list.is_empty() => f.render_widget(
            Paragraph::new("No folders yet. Press 3 to import files.")
                .block(panel("Folders", true)),
            left,
        ),
        Some(Ok(list)) => {
            let width = left.width.saturating_sub(4) as usize;
            let items: Vec<ListItem> = list
                .iter()
                .map(|fo| {
                    let count = fo.documents.clone().unwrap_or_default();
                    let name_w = width.saturating_sub(count.chars().count() + 1);
                    let name: String = fo.name.chars().take(name_w).collect();
                    let pad = " "
                        .repeat(width.saturating_sub(name.chars().count() + count.chars().count()));
                    ListItem::new(Line::from(vec![
                        Span::raw(name),
                        Span::raw(pad),
                        Span::styled(count, dim()),
                    ]))
                })
                .collect();
            let mut state = ListState::default().with_selected(Some(app.folder_sel));
            let w = List::new(items)
                .block(panel(&format!("Folders ({})", list.len()), true))
                .highlight_style(Style::new().fg(ACCENT).add_modifier(Modifier::BOLD))
                .highlight_symbol("› ");
            f.render_stateful_widget(w, left, &mut state);
        }
    }
    let Some(folder) = app.selected_folder() else {
        f.render_widget(panel("Summary", false), right);
        return;
    };
    let body: Vec<Line> = match app.summaries.get(&folder.name) {
        Some(Ok(s)) if s.is_empty() => vec![Line::from(vec![
            Span::styled(SPIN[app.tick % 10].to_string(), accent()),
            Span::raw(" Reading the summary…"),
        ])],
        Some(Ok(s)) => s.lines().map(|l| Line::raw(l.to_string())).collect(),
        Some(Err(e)) => vec![Line::from(Span::styled(
            e.clone(),
            Style::new().fg(Color::Red),
        ))],
        None => vec![],
    };
    f.render_widget(
        Paragraph::new(body)
            .wrap(Wrap { trim: false })
            .block(panel(&folder.name, false)),
        right,
    );
}

fn import(f: &mut Frame, area: Rect, app: &App) {
    let [form, progress] =
        Layout::vertical([Constraint::Length(6), Constraint::Min(3)]).areas(area);
    let editing_path = app.editing && app.field == 0;
    let editing_folder = app.editing && app.field == 1;
    let lines = vec![
        Line::from(vec![Span::styled("Files   ", dim())]).patch_style(Style::default()),
        input_line(
            &app.path,
            editing_path,
            "a file or a folder, e.g. ~/Downloads/contracts",
        ),
        Line::from(vec![Span::styled("Folder  ", dim())]),
        input_line(
            &app.target,
            editing_folder,
            "folder in Hippocampus, e.g. Contracts (new names are created)",
        ),
    ];
    f.render_widget(
        Paragraph::new(lines).block(panel("Import", app.editing)),
        form,
    );

    if app.imports.is_empty() {
        f.render_widget(
            Paragraph::new(Span::styled("Type a path and a folder, then press Enter. Folders are imported with everything inside.", dim()))
                .wrap(Wrap { trim: true })
                .block(panel("Progress", false)),
            progress,
        );
        return;
    }
    let width = app
        .imports
        .iter()
        .map(|i| i.name.chars().count())
        .max()
        .unwrap_or(10)
        .min(40);
    let items: Vec<ListItem> = app
        .imports
        .iter()
        .map(|i| {
            let (mark, style) = match &i.stage {
                Stage::Done => ("✔".to_string(), Style::new().fg(Color::Green)),
                Stage::Failed(_) => ("✖".to_string(), Style::new().fg(Color::Red)),
                Stage::Queued => ("·".to_string(), dim()),
                _ => (SPIN[app.tick % 10].to_string(), accent()),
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
        progress,
    );
}
