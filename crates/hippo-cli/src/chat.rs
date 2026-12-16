//! Chat: Hippocampus finds the extracts (one search per question), the user's own AI
//! writes the answer citing them. Shared by `hippo ask` and the Chat view of `hippo cli`.

use hippo_core::Client;
use hippo_core::ai::{self, AiConfig, Turn};
use hippo_core::api::SearchRequest;

use crate::model::{self, Hit};

const MAX_EXTRACTS: usize = 8;
const MAX_EXTRACT_CHARS: usize = 2000;

/// One finished exchange, kept for follow-up questions.
#[derive(Debug, Clone)]
pub struct Exchange {
    pub question: String,
    pub answer: String,
}

/// The words sent to search: a short follow-up gets the previous question for context.
pub fn search_query(question: &str, history: &[Exchange]) -> String {
    match history.last() {
        Some(prev) if question.split_whitespace().count() < 8 => {
            format!("{} {}", prev.question, question)
        }
        _ => question.to_string(),
    }
}

/// The conversation sent to the AI: earlier questions and answers as they were,
/// then this question with its extracts.
pub fn turns(question: &str, history: &[Exchange], hits: &[Hit]) -> Vec<Turn> {
    let mut t = Vec::new();
    for ex in history {
        t.push(Turn {
            role: "user".into(),
            text: ex.question.clone(),
        });
        t.push(Turn {
            role: "assistant".into(),
            text: ex.answer.clone(),
        });
    }
    let extracts: Vec<(String, String, String)> = hits
        .iter()
        .take(MAX_EXTRACTS)
        .map(|h| {
            (
                h.title.clone(),
                h.place(),
                h.text.chars().take(MAX_EXTRACT_CHARS).collect(),
            )
        })
        .collect();
    t.push(Turn {
        role: "user".into(),
        text: ai::question_with_extracts(question, &extracts),
    });
    t
}

/// Runs one question: checks that the AI answers (so a failure costs no credits),
/// then the search (reported through `on_hits`), then the streamed answer.
pub async fn ask(
    client: &Client,
    cfg: &AiConfig,
    history: &[Exchange],
    question: &str,
    folder: Option<String>,
    on_hits: impl FnOnce(&[Hit]),
    on_text: impl FnMut(&str),
) -> anyhow::Result<(String, Vec<Hit>)> {
    ai::check(cfg).await?;
    let req = SearchRequest {
        query: search_query(question, history),
        folder_name: folder,
        ..Default::default()
    };
    let found = client.search(&req).await?;
    let mut hits = model::hits(&found);
    hits.truncate(MAX_EXTRACTS);
    on_hits(&hits);
    let answer = ai::answer(cfg, &turns(question, history, &hits), on_text).await?;
    Ok((answer, hits))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_follow_up_carries_context() {
        let h = vec![Exchange {
            question: "Notice period for CloudOps?".into(),
            answer: "3 months [S1].".into(),
        }];
        assert_eq!(
            search_query("and Nordic?", &h),
            "Notice period for CloudOps? and Nordic?"
        );
        assert_eq!(
            search_query(
                "What does the lease say about early termination by the tenant?",
                &h
            ),
            "What does the lease say about early termination by the tenant?"
        );
    }

    #[test]
    fn turns_keep_history_and_number_extracts() {
        let h = vec![Exchange {
            question: "Q1".into(),
            answer: "A1".into(),
        }];
        let hits = vec![Hit {
            title: "Doc".into(),
            text: "Body".into(),
            ..Default::default()
        }];
        let t = turns("Q2", &h, &hits);
        assert_eq!(t.len(), 3);
        assert_eq!(t[1].text, "A1");
        assert!(t[2].text.contains("[S1] Doc"));
        assert!(t[2].text.ends_with("Question: Q2"));
    }
}
