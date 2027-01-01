use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Deserialize)]
pub struct Suite {
    pub documents: BTreeMap<String, String>,
    pub cases: Vec<Case>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RetryMode {
    Quick,
    Agent,
}

#[derive(Deserialize, Serialize)]
pub struct Case {
    pub id: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_mode: Option<RetryMode>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<crate::conversation::Turn>,
    pub question: String,
    pub scope: Option<String>,
    // Empty facts and evidence mean the question should be declined.
    pub facts: Vec<String>,
    // Custom cases require exact excerpts. MTRAG labels whole reference passages.
    pub evidence: Vec<(String, Option<String>)>,
}

#[derive(Deserialize)]
struct Task {
    task_id: String,
    #[serde(rename = "Collection")]
    domain: String,
    #[serde(alias = "Answerability")]
    answerability: Vec<String>,
    input: Vec<Turn>,
    targets: Vec<Turn>,
    contexts: Vec<ContextPassage>,
}
#[derive(Deserialize)]
struct Turn {
    text: String,
    speaker: String,
}
#[derive(Deserialize)]
struct ContextPassage {
    document_id: String,
    text: String,
}

// Pool all first-turn passages before slicing the questions. This prevents a
// smaller sample from receiving an easier retrieval problem.
pub(super) fn mtrag(data: &str) -> Result<Suite> {
    let mut documents = BTreeMap::new();
    let mut names = BTreeMap::new();
    let mut cases = Vec::new();
    for (i, line) in data.lines().enumerate() {
        let t: Task = serde_json::from_str(line)
            .with_context(|| format!("Invalid task on line {}", i + 1))?;
        let [user] = t.input.as_slice() else { continue };
        ensure!(user.speaker == "user", "Expected first user turn");
        let mut evidence = vec![];
        for p in t.contexts {
            let body = p.text.trim().to_owned();
            let id = names
                .entry(body.clone())
                .or_insert_with(|| format!("{}/{}", t.domain, p.document_id));
            if let Some(previous) = documents.insert(id.clone(), body.clone()) {
                ensure!(body == previous, "Conflicting passage ID {id}");
            }
            evidence.push((id.clone(), None));
        }
        evidence.sort();
        evidence.dedup();
        let facts = match t.answerability.first().map(String::as_str) {
            Some("ANSWERABLE") => vec![
                t.targets
                    .first()
                    .context("Missing reference answer")?
                    .text
                    .clone(),
            ],
            Some("UNANSWERABLE") => vec![],
            _ => continue,
        };
        cases.push(Case {
            id: t.task_id,
            kind: t.domain,
            retry_mode: None,
            history: vec![],
            question: user.text.clone(),
            scope: None,
            facts,
            evidence,
        });
    }
    Ok(Suite { documents, cases })
}

pub fn load(path: Option<&str>, offset: usize, limit: usize) -> Result<Suite> {
    ensure!(limit > 0, "Limit must be positive");
    let mut suite = if let Some(path) = path {
        let input = std::fs::read_to_string(path)?;
        if path.ends_with(".dialogue.json") {
            serde_json::from_str(&input)?
        } else {
            mtrag(&input)?
        }
    } else {
        serde_json::from_str(include_str!("custom.json"))?
    };
    let mut ids = HashSet::new();
    ensure!(
        !suite.documents.is_empty() && suite.documents.values().all(|d| !d.trim().is_empty()),
        "Empty corpus"
    );
    for c in &suite.cases {
        ensure!(
            !c.id.is_empty() && ids.insert(&c.id),
            "Invalid or duplicate ID {}",
            c.id
        );
        ensure!(
            !c.question.trim().is_empty()
                && c.facts.is_empty() == c.evidence.is_empty()
                && c.facts.iter().all(|s| !s.trim().is_empty()),
            "Bad reference for {}",
            c.id
        );
        ensure!(
            c.scope
                .as_ref()
                .is_none_or(|s| suite.documents.contains_key(s)),
            "Unknown scope for {}",
            c.id
        );
        for (name, quote) in &c.evidence {
            let body = suite
                .documents
                .get(name)
                .context("Unknown evidence document")?;
            ensure!(
                quote
                    .as_ref()
                    .is_none_or(|s| !s.trim().is_empty() && body.contains(s))
                    && c.scope.as_ref().is_none_or(|s| s == name),
                "Missing or out-of-scope evidence in {} ({name})",
                c.id
            );
        }
    }
    suite.cases = suite.cases.into_iter().skip(offset).take(limit).collect();
    ensure!(!suite.cases.is_empty(), "No cases selected");
    Ok(suite)
}
