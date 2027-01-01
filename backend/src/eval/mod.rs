//! CLI-only, paired evaluations against an ephemeral Qdrant collection.
pub(crate) mod data;
mod report;
mod score;
#[cfg(test)]
mod tests;
use crate::{
    App, chunking,
    documents::{Document, Passage},
    embeddings::DIMENSIONS,
};
use anyhow::{Context, Result, bail, ensure};
use data::{Case, Suite};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{cell::RefCell, collections::BTreeMap, time::Instant};
use uuid::Uuid;

const CHAT_MODELS: &[(&str, &str)] = &[
    ("qwen", crate::innkube::DEFAULT_CHAT),
    ("gemma", "gemma4-31b-it"),
    ("qwen-small", "qwen38-27b"),
];

fn select_models(selection: &str) -> Result<&'static [(&'static str, &'static str)]> {
    if selection == "all" {
        return Ok(CHAT_MODELS);
    }
    let index = CHAT_MODELS
        .iter()
        .position(|(alias, _)| *alias == selection)
        .context("Choose qwen, gemma, qwen-small or all")?;
    Ok(&CHAT_MODELS[index..=index])
}

#[derive(Deserialize)]
pub struct Usage {
    total_tokens: Option<u64>,
}

#[derive(Default, Serialize)]
struct Trace {
    stage: &'static str,
    failure: Option<&'static str>,
    finish_reasons: Vec<&'static str>,
    rate_limited: bool,
    chat_calls: usize,
    embedding_calls: usize,
    rerank_calls: usize,
    rerank_input_tokens: Vec<Option<u64>>,
    reported_tokens: Vec<Option<u64>>,
    lookups: Vec<Lookup>,
    candidate_pools: Vec<Vec<String>>,
    auto_mode: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    resolution: Option<serde_json::Value>,
}

#[derive(Serialize)]
struct Lookup {
    query: Option<String>,
    hits: Vec<Passage>,
}

// Scope measurements to one future. Server requests never retain benchmark traces.
tokio::task_local! {static TRACE: RefCell<Trace>;}
fn record(f: impl FnOnce(&mut Trace)) {
    let _ = TRACE.try_with(|t| f(&mut t.borrow_mut()));
}
pub fn chat_call() {
    record(|t| t.chat_calls += 1)
}
pub fn stage(name: &'static str) {
    record(|t| t.stage = name)
}
pub fn failure(reason: &'static str) {
    record(|t| t.failure = Some(reason))
}
pub fn finish(reason: &str) {
    // Keep diagnostic labels bounded and discard provider text.
    record(|t| {
        t.finish_reasons.push(match reason {
            "stop" => "stop",
            "length" => "length",
            "tool_calls" => "tool_calls",
            "content_filter" => "content_filter",
            _ => "other",
        })
    })
}
pub fn rate_limited() {
    record(|t| t.rate_limited = true)
}
pub fn embedding_call() {
    record(|t| t.embedding_calls += 1)
}
pub fn rerank_call() {
    record(|t| t.rerank_calls += 1)
}
pub fn rerank_usage(tokens: Option<u64>) {
    record(|t| t.rerank_input_tokens.push(tokens))
}
pub fn usage(u: Option<Usage>) {
    record(|t| t.reported_tokens.push(u.and_then(|v| v.total_tokens)))
}
pub fn candidates(pool: &[Passage]) {
    record(|t| {
        t.candidate_pools
            .push(pool.iter().map(|p| p.document.name.clone()).collect());
    })
}

pub fn retrieved(query: Option<&str>, hits: &[Passage]) {
    record(|t| {
        t.lookups.push(Lookup {
            query: query.map(str::to_owned),
            hits: hits.to_vec(),
        })
    })
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Answered,
    Abstained,
    Clarified,
    Error(String),
}

#[derive(Serialize)]
struct Trial {
    outcome: Outcome,
    answer: Option<crate::llm::Answer>,
    scores: Option<score::Scores>,
    elapsed_ms: u128,
    trace: Trace,
}

async fn trial(
    app: &App,
    c: &Case,
    scope: Option<Uuid>,
    agent_k: Option<usize>,
    public: bool,
) -> Trial {
    let start = Instant::now();
    let (result, trace) = TRACE
        .scope(RefCell::default(), async {
            let reply = async {
                let question = if c.history.is_empty() {
                    c.question.clone()
                } else {
                    stage("resolve");
                    let action = app.standalone(&c.question, scope, &c.history).await?;
                    record(|t| t.resolution = Some(json!(action)));
                    match action {
                        crate::conversation::Resolution::Search { question } => question,
                        crate::conversation::Resolution::Clarify { clarify } => {
                            return Ok((
                                crate::llm::Answer {
                                    answer: clarify,
                                    sources: vec![],
                                    retrieved: vec![],
                                },
                                true,
                            ));
                        }
                        crate::conversation::Resolution::Replay { .. } => {
                            return Err(crate::AppError::Invalid(
                                "Reference history has no replayable source list.",
                            ));
                        }
                    }
                };
                record(|trace| {
                    trace.auto_mode = Some(if crate::agent::needs_investigation(&question) {
                        "agent"
                    } else {
                        "quick"
                    })
                });
                if let Some(k) = agent_k {
                    app.investigate_with_first_k(&question, scope, k, |_| {})
                        .await
                        .map(|r| {
                            (
                                r.answer,
                                matches!(r.steps.last(), Some(crate::agent::Step::Clarify)),
                            )
                        })
                } else {
                    app.ask(question, scope).await.map(|a| (a, false))
                }
            }
            .await;
            (reply, TRACE.with(|t| t.take()))
        })
        .await;
    let elapsed_ms = start.elapsed().as_millis();
    if scope.is_some_and(|id| {
        trace
            .lookups
            .iter()
            .flat_map(|l| &l.hits)
            .any(|p| p.document.id != id)
    }) {
        return Trial {
            outcome: Outcome::Error("Retrieved an out-of-scope passage".into()),
            answer: None,
            scores: None,
            elapsed_ms,
            trace,
        };
    }
    match result {
        Ok((a, clarified)) => {
            let outcome = if clarified {
                Outcome::Clarified
            } else if a.sources.is_empty() {
                Outcome::Abstained
            } else {
                Outcome::Answered
            };
            let mut scores = score::score(c, public, &a, &trace.lookups);
            // Fixtures expecting an explicit abstention should not reward a follow-up.
            if clarified && c.facts.is_empty() {
                scores.passed = Some(false);
            }
            Trial {
                outcome,
                answer: Some(a),
                scores: Some(scores),
                elapsed_ms,
                trace,
            }
        }
        Err(e) => Trial {
            outcome: Outcome::Error(e.to_string()),
            answer: None,
            scores: None,
            elapsed_ms,
            trace,
        },
    }
}

#[derive(Serialize)]
struct Pair<'a> {
    case: &'a Case,
    quick: Trial,
    agent: Trial,
}

async fn compare(app: &App, suite: &Suite, public: bool, first_k: usize) -> Result<()> {
    let mut ids = BTreeMap::new();
    let mut corpus = vec![];
    for (name, body) in &suite.documents {
        let chunks = chunking::split(body.trim());
        ensure!(
            !chunks.is_empty() && chunks.len() <= chunking::MAX_CHUNKS,
            "Invalid fixture size"
        );
        let doc = Document {
            id: Uuid::new_v4(),
            name: name.clone(),
            chunks: chunks.len(),
        };
        ids.insert(name, doc.id);
        corpus.push((doc, chunks));
    }
    // Batch short reference passages across documents just during fixture setup.
    let text: Vec<_> = corpus
        .iter()
        .flat_map(|(_, chunks)| chunks.iter().cloned())
        .collect();
    let mut vectors = vec![];
    for batch in text.chunks(32) {
        vectors.extend(app.embed(batch).await?)
    }
    let mut vectors = vectors.into_iter();
    for (doc, chunks) in corpus {
        app.store(
            &doc,
            chunks,
            vectors.by_ref().take(doc.chunks).collect(),
            &[],
        )
        .await?;
    }
    let models = app.models().await?;
    println!(
        "{}",
        json!({"event":"run","provider":"innkube","suite":if public{"mtrag"}else{"custom-v1"},
        "models":models,"response_cache_bypass_requested":true,
        "retrieval":if app.reranker.is_some(){"hybrid_rerank"}else{"vector"},
        "candidate_cap":if app.reranker.is_some(){Some(crate::rerank::POOL)}else{None},
        "cases":suite.cases.len(),"documents":ids.len(),
        "revision":std::env::var("FOLIO_REVISION").ok(),"dimensions":DIMENSIONS,
        "dataset_version":std::env::var("FOLIO_DATASET_VERSION").ok(),
        "chunk_chars":chunking::WINDOW,"overlap":chunking::OVERLAP,
        "first_search_k":{"quick":5,"agent":first_k},"agent_followup_k":crate::agent::RESULTS})
    );
    if suite.cases.iter().any(|c| c.retry_mode.is_some()) {
        let mut errors = 0;
        for (i, c) in suite.cases.iter().enumerate() {
            let mode = c.retry_mode.context("Missing retry mode")?;
            let scope = c.scope.as_ref().map(|name| ids[name]);
            let depth = matches!(mode, data::RetryMode::Agent).then_some(first_k);
            let result = trial(app, c, scope, depth, public).await;
            println!(
                "{}",
                json!({"event":"retry","id":c.id,"mode":mode,"trial":result})
            );
            eprintln!(
                "{}/{} {} {} {}ms",
                i + 1,
                suite.cases.len(),
                c.id,
                json!(mode),
                result.elapsed_ms
            );
            ensure!(!result.trace.rate_limited, "Rate limited during retry");
            errors += usize::from(result.scores.is_none());
        }
        ensure!(errors == 0, "{errors} retries still unscored");
        return Ok(());
    }
    let mut pairs = Vec::new();
    for (i, c) in suite.cases.iter().enumerate() {
        let scope = c.scope.as_ref().map(|name| ids[name]);
        let run = |agent: bool| trial(app, c, scope, agent.then_some(first_k), public);
        let agent_first = i % 2 == 1;
        let first = run(agent_first).await;
        if first.trace.rate_limited {
            println!(
                "{}",
                json!({"event":"interrupted","case":c.id,"agent_first":agent_first,"trial":first})
            );
            if !pairs.is_empty() {
                report::summarize(&pairs, public)?;
            }
            bail!("Rate limited on {}. Pause before retrying.", c.id);
        }
        let second = run(!agent_first).await;
        let limited = second.trace.rate_limited;
        let (quick, agent) = if agent_first {
            (second, first)
        } else {
            (first, second)
        };
        eprintln!(
            "{}/{} {}  Quick {}ms  Agent {}ms",
            i + 1,
            suite.cases.len(),
            c.id,
            quick.elapsed_ms,
            agent.elapsed_ms
        );
        let pair = Pair {
            case: c,
            quick,
            agent,
        };
        println!("{}", serde_json::to_string(&pair)?);
        pairs.push(pair);
        if limited {
            eprintln!("Rate limited on {}. Pause before retrying.", c.id);
            bail!("Rate limited during paired evaluation");
        }
    }
    report::summarize(&pairs, public)
}

async fn isolated(mut app: App, suite: &Suite, public: bool, depth: Option<usize>) -> Result<()> {
    let first_k = depth.unwrap_or_else(|| app.first_search_depth());
    let (base, _) = app
        .collection
        .rsplit_once('/')
        .context("Invalid collection URL")?;
    app.collection = format!("{base}/folio_eval_{}", Uuid::new_v4().simple());
    // Direct create must succeed before we can own or delete the collection.
    app.http
        .put(&app.collection)
        .json(&json!({"vectors":{"size":DIMENSIONS,"distance":"Cosine"}}))
        .send()
        .await?
        .error_for_status()?;
    eprintln!(
        "Temporary collection {}",
        app.collection.rsplit('/').next().unwrap()
    );
    let result = tokio::select! {
        result=compare(&app,suite,public,first_k)=>result,
        _=tokio::signal::ctrl_c()=>Err(anyhow::anyhow!("Evaluation cancelled")),
    };
    app.http
        .delete(&app.collection)
        .send()
        .await?
        .error_for_status()?;
    result
}

pub async fn run(args: &[String]) -> Result<()> {
    let mut args = args.iter().map(String::as_str);
    let path = match args.next() {
        Some("custom") => None,
        Some("mtrag") => Some(args.next().context("Provide reference.jsonl")?),
        _ => bail!("Choose custom or mtrag <reference.jsonl>"),
    };
    let (mut live, mut offset, mut limit) = (false, 0, None);
    let mut ids = None;
    let mut selection = None;
    let mut first_k = None;
    while let Some(flag) = args.next() {
        match flag {
            "--live" => live = true,
            "--agent-first-k" => {
                let depth = args
                    .next()
                    .context("Expected first search depth")?
                    .parse()?;
                ensure!(
                    (1..=8).contains(&depth),
                    "Agent first search depth must be 1 to 8"
                );
                first_k = Some(depth);
            }
            "--model" => {
                ensure!(selection.is_none(), "Specify --model once");
                selection = Some(select_models(args.next().context("Expected model alias")?)?);
            }
            "--limit" => limit = Some(args.next().context("Expected limit")?.parse()?),
            "--offset" => offset = args.next().context("Expected offset")?.parse()?,
            "--ids" => ids = Some(args.next().context("Expected comma-separated case IDs")?),
            _ => bail!("Unknown evaluation flag {flag}"),
        }
    }
    let mut suite = data::load(
        path,
        offset,
        limit.unwrap_or(if live && ids.is_none() { 3 } else { usize::MAX }),
    )?;
    if let Some(ids) = ids {
        ensure!(
            limit.is_none() && offset == 0,
            "Use --ids independently of limit and offset"
        );
        let names: Vec<_> = ids.split(',').collect();
        suite.cases.retain(|c| names.contains(&c.id.as_str()));
        ensure!(
            suite.cases.len() == names.len(),
            "Unknown or duplicate case ID"
        );
    }
    eprintln!(
        "Validated {} cases over {} passages/documents",
        suite.cases.len(),
        suite.documents.len()
    );
    if let Some(models) = selection {
        for (alias, id) in models {
            eprintln!("Benchmark model {alias} ({id})");
            if live {
                // A fresh process-local model cache prevents reuse of the previous chat ID.
                let mut app = App::from_env()?;
                app.chat_model = (*id).to_owned();
                isolated(app, &suite, path.is_some(), first_k).await?;
            }
        }
    } else if live {
        isolated(App::from_env()?, &suite, path.is_some(), first_k).await?;
    }
    Ok(())
}
