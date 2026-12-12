//! `hippo ai setup | status | forget` and `hippo ask`.

use std::io::{IsTerminal, Write};

use anyhow::bail;
use hippo_core::ai::{self, AiChoice, AiConfig, Provider};
use hippo_core::config::ConfigFile;
use hippo_core::{Client, Error};
use serde_json::json;

use crate::chat;
use crate::commands::{spinner, terminal_width, wrap};
use crate::output::*;

fn prompt_line(q: &str) -> anyhow::Result<String> {
    eprint!("{q}");
    std::io::stderr().flush()?;
    let mut s = String::new();
    std::io::stdin().read_line(&mut s)?;
    Ok(s.trim().to_string())
}

/// Reads a secret without showing it (a dot per character).
fn prompt_secret(q: &str) -> anyhow::Result<String> {
    use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
    use ratatui::crossterm::terminal;
    if !std::io::stdin().is_terminal() {
        let mut s = String::new();
        std::io::stdin().read_line(&mut s)?;
        return Ok(s.trim().to_string());
    }
    eprint!("{q}");
    std::io::stderr().flush()?;
    terminal::enable_raw_mode()?;
    let mut s = String::new();
    let result = loop {
        match event::read() {
            Ok(Event::Key(k)) if k.kind == KeyEventKind::Press => match k.code {
                KeyCode::Enter => break Ok(()),
                KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                    break Err(anyhow::anyhow!("cancelled"));
                }
                KeyCode::Backspace => {
                    if s.pop().is_some() {
                        eprint!("\x08 \x08");
                    }
                }
                KeyCode::Char(c) => {
                    s.push(c);
                    eprint!("•");
                }
                _ => {}
            },
            Ok(Event::Paste(p)) => {
                s.push_str(&p);
                eprint!("{}", "•".repeat(p.chars().count()));
            }
            Ok(_) => {}
            Err(e) => break Err(e.into()),
        }
        let _ = std::io::stderr().flush();
    };
    terminal::disable_raw_mode()?;
    eprintln!();
    result?;
    Ok(s.trim().to_string())
}

pub async fn setup(provider: Option<String>, model: Option<String>) -> anyhow::Result<()> {
    let interactive = std::io::stdin().is_terminal();
    let provider = match provider {
        Some(p) => Provider::parse(&p).ok_or_else(|| {
            Error::InvalidInput("Provider: anthropic, gemini, openai or ollama.".into())
        })?,
        None if interactive => {
            eprintln!("{}", err_bold("Which AI writes chat answers?"));
            for (i, p) in Provider::ALL.iter().enumerate() {
                let found = p
                    .key_env()
                    .iter()
                    .find(|v| std::env::var(v).is_ok_and(|k| !k.is_empty()));
                let note = match found {
                    Some(v) => format!("  (key found in {v})"),
                    None if !p.needs_key() => "  (runs on this computer, no key)".into(),
                    None => String::new(),
                };
                eprintln!(
                    "  {}  {}{}",
                    err_bold(&(i + 1).to_string()),
                    p.label(),
                    err_dim(&note)
                );
            }
            let n: usize = prompt_line("Number: ")?.parse().unwrap_or(0);
            *Provider::ALL
                .get(n.wrapping_sub(1))
                .ok_or_else(|| Error::InvalidInput("Pick 1 to 4.".into()))?
        }
        None => bail!(Error::InvalidInput(
            "Give --provider when not in a terminal.".into()
        )),
    };

    let mut choice = AiChoice {
        provider: Some(provider),
        model: None,
        ollama_url: None,
    };
    if provider == Provider::Ollama {
        let url = if interactive {
            let u = prompt_line("Ollama address [http://127.0.0.1:11434]: ")?;
            if u.is_empty() {
                "http://127.0.0.1:11434".to_string()
            } else {
                u
            }
        } else {
            "http://127.0.0.1:11434".to_string()
        };
        let models = ai::ollama_models(&url).await?;
        if models.is_empty() {
            bail!(Error::InvalidInput(
                "Ollama has no models yet. Pull one first, e.g. `ollama pull llama3.2`.".into()
            ));
        }
        let picked = match model {
            Some(m) => m,
            None if interactive => {
                for (i, m) in models.iter().enumerate() {
                    eprintln!("  {}  {m}", err_bold(&(i + 1).to_string()));
                }
                let n: usize = prompt_line("Model number [1]: ")?.parse().unwrap_or(1);
                models
                    .get(n.saturating_sub(1))
                    .cloned()
                    .unwrap_or_else(|| models[0].clone())
            }
            None => models[0].clone(),
        };
        choice.model = Some(picked);
        choice.ollama_url = Some(url);
    } else {
        let env_key = provider
            .key_env()
            .iter()
            .find(|v| std::env::var(v).is_ok_and(|k| !k.is_empty()));
        let key = match env_key {
            Some(v)
                if interactive
                    && prompt_line(&format!("Use the key in {v}? [Y/n] "))?.to_lowercase()
                        != "n" =>
            {
                None
            }
            _ => {
                let k = prompt_secret(&format!("{} API key (hidden): ", provider.label()))?;
                if k.is_empty() {
                    bail!(Error::InvalidInput("No key given.".into()));
                }
                Some(k)
            }
        };
        if let Some(k) = key {
            let where_ = ai::key_store(provider).save_raw(&k).await?;
            eprintln!("{} Key saved in the {where_}.", err_ok("✔"));
        }
        let default = provider.default_model();
        let m = match model {
            Some(m) => m,
            None if interactive => {
                let m = prompt_line(&format!("Model [{default}]: "))?;
                if m.is_empty() { default.to_string() } else { m }
            }
            None => default.to_string(),
        };
        choice.model = Some(m);
    }
    let mut cfg = ConfigFile::load()?;
    cfg.ai = Some(choice.clone());
    cfg.save()?;
    eprintln!(
        "{} Chat answers come from {} ({}). Try: hippo ask \"your question\"",
        err_ok("✔"),
        provider.label(),
        choice.model.unwrap_or_default()
    );
    Ok(())
}

pub async fn status(json_out: bool) -> anyhow::Result<()> {
    match AiConfig::load().await {
        Ok(c) => {
            if json_out {
                print_json(
                    &json!({"provider": c.provider.id(), "model": c.model, "key": c.key_source}),
                );
            } else {
                println!("{}  {}", dim("Provider"), c.provider.label());
                println!(
                    "{}  {}",
                    dim("Model   "),
                    if c.model.is_empty() {
                        "first local model"
                    } else {
                        &c.model
                    }
                );
                println!("{}  {}", dim("Key     "), c.key_source);
            }
            Ok(())
        }
        Err(e) => {
            if json_out {
                print_json(&json!({"provider": null, "error": e.to_string()}));
                Ok(())
            } else {
                Err(e.into())
            }
        }
    }
}

pub async fn forget(provider: Option<String>) -> anyhow::Result<()> {
    let list: Vec<Provider> = match provider {
        Some(p) => vec![Provider::parse(&p).ok_or_else(|| {
            Error::InvalidInput("Provider: anthropic, gemini, openai or ollama.".into())
        })?],
        None => Provider::ALL.to_vec(),
    };
    for p in list {
        ai::key_store(p).delete().await?;
    }
    let mut cfg = ConfigFile::load()?;
    cfg.ai = None;
    cfg.save()?;
    eprintln!("{} Saved AI keys and choice removed.", err_ok("✔"));
    Ok(())
}

pub async fn ask(
    client: &Client,
    question: &str,
    folder: Option<String>,
    json_out: bool,
) -> anyhow::Result<()> {
    let cfg = AiConfig::load().await?;
    let pb = spinner(&match &folder {
        Some(f) => format!("Searching {f}…"),
        None => "Searching…".into(),
    });
    let streaming = !json_out;
    let mut started = false;
    let pb2 = pb.clone();
    let (answer, hits) = chat::ask(
        client,
        &cfg,
        &[],
        question,
        folder,
        |h| pb2.set_message(format!("Writing the answer from {} extracts…", h.len())),
        |t| {
            if streaming {
                if !started {
                    pb.finish_and_clear();
                    started = true;
                }
                print!("{t}");
                let _ = std::io::stdout().flush();
            }
        },
    )
    .await
    .inspect_err(|_| pb.finish_and_clear())?;
    pb.finish_and_clear();
    if json_out {
        let sources: Vec<_> = hits
            .iter()
            .enumerate()
            .map(|(i, h)| json!({"n": i + 1, "title": h.title, "place": h.place(), "text": h.text, "link": h.link}))
            .collect();
        print_json(
            &json!({"answer": answer, "sources": sources, "provider": cfg.provider.id(), "model": cfg.model}),
        );
        return Ok(());
    }
    println!("\n");
    if !hits.is_empty() {
        println!("{}", dim("Sources"));
        let w = terminal_width().saturating_sub(6).clamp(30, 100);
        for (i, h) in hits.iter().enumerate() {
            let line = format!("{}  {}", h.title, h.place());
            for (j, l) in wrap(&line, w).into_iter().enumerate() {
                if j == 0 {
                    println!("{} {}", accent(&format!("[S{}]", i + 1)), l);
                } else {
                    println!("     {}", dim(&l));
                }
            }
        }
    }
    println!(
        "{}",
        dim(&format!(
            "Answer by {} · one Hippocampus search",
            cfg.model_label()
        ))
    );
    Ok(())
}

trait ModelLabel {
    fn model_label(&self) -> String;
}

impl ModelLabel for AiConfig {
    fn model_label(&self) -> String {
        if self.model.is_empty() {
            self.provider.label().to_string()
        } else {
            format!("{} ({})", self.model, self.provider.label())
        }
    }
}
