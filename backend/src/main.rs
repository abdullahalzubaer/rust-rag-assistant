mod agent;
mod api;
mod chunking;
mod conversation;
mod documents;
mod embeddings;
mod eval;
mod innkube;
mod llm;
mod rerank;
mod retrieval;

use anyhow::{Context, bail};
use reqwest::{Client, RequestBuilder};
use serde::de::DeserializeOwned;
use std::{env, path::Path, sync::Arc, time::Duration};
use tokio::sync::Semaphore;

#[derive(Debug, PartialEq, thiserror::Error)]
enum AppError {
    #[error("{0}")]
    Invalid(&'static str),
    #[error("{0}")]
    Service(&'static str),
}

type Result<T> = std::result::Result<T, AppError>;

struct App {
    http: Client,
    gateway: String,
    key: String,
    chat_model: String,
    embedding_model: String,
    reranker: Option<String>,
    models: tokio::sync::OnceCell<innkube::Models>,
    collection: String,
    uploads: Semaphore,
}

impl App {
    fn from_env() -> anyhow::Result<Self> {
        let key = env::var("innkube_api").context("Set innkube_api in .env")?;
        if key.trim().is_empty() {
            bail!("Set innkube_api in .env");
        }
        let qdrant = env::var("QDRANT_URL").unwrap_or_else(|_| "http://127.0.0.1:6333".into());
        Ok(Self {
            http: Client::builder()
                .connect_timeout(Duration::from_secs(5))
                .timeout(Duration::from_secs(90))
                .build()?,
            gateway: innkube::BASE.into(),
            key,
            chat_model: env::var("INNKUBE_CHAT_MODEL")
                .unwrap_or_else(|_| innkube::DEFAULT_CHAT.into()),
            embedding_model: innkube::EMBEDDING.into(),
            reranker: match env::var("INNKUBE_RERANK_MODEL") {
                Ok(name) if name.eq_ignore_ascii_case("off") => None,
                Ok(name) if !name.trim().is_empty() => Some(name.trim().to_owned()),
                _ => Some(innkube::RERANKER.into()),
            },
            models: tokio::sync::OnceCell::new(),
            collection: format!(
                "{}/collections/folio_innkube_octen8b_v1",
                qdrant.trim_end_matches('/')
            ),
            uploads: Semaphore::new(2),
        })
    }

    fn innkube_request(&self, endpoint: &str, mut body: serde_json::Value) -> RequestBuilder {
        // Apply the same cache bypass to chat, embeddings and reranking.
        body["cache"] = serde_json::json!({"no-cache": true});
        self.http
            .post(format!("{}/{endpoint}", self.gateway))
            .bearer_auth(&self.key)
            .header(reqwest::header::CACHE_CONTROL, "no-cache, no-store")
            .json(&body)
    }
}

// Never forward a provider's raw error body (which may contain private text) to the UI.
async fn send<T: DeserializeOwned>(request: RequestBuilder, message: &'static str) -> Result<T> {
    let response = request
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| {
            if e.is_timeout() {
                eval::failure("request_timeout");
            }
            if e.status() == Some(reqwest::StatusCode::TOO_MANY_REQUESTS) {
                eval::rate_limited();
            }
            eprintln!("{message} {e}");
            AppError::Service(message)
        })?;
    response.json().await.map_err(|e| {
        eprintln!("Unexpected service response: {e}");
        AppError::Service(message)
    })
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let args: Vec<_> = env::args().skip(1).collect();
    let usage = "Usage: rust-rag-assistant [serve | models | ingest <path> | ask [--agent] [--document UUID] <question> | list | eval (custom | mtrag <reference.jsonl>) [--live] [--agent-first-k 1..5] [--limit N] [--offset N] [--ids LIST]]";
    if matches!(args.first().map(String::as_str), Some("--help" | "-h")) {
        println!("{usage}");
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "eval") {
        return eval::run(&args[1..]).await;
    }
    let app = Arc::new(App::from_env()?);
    if let [command, file, count] = args.as_slice()
        && command == "eval-resolver"
    {
        let suite: eval::data::Suite = serde_json::from_str(&std::fs::read_to_string(file)?)?;
        let repeats: usize = count.parse()?;
        anyhow::ensure!((1..=10).contains(&repeats), "Expected 1 to 10 repetitions");
        for attempt in 1..=repeats {
            for case in suite.cases.iter().filter(|c| !c.history.is_empty()) {
                let action = app.standalone(&case.question, None, &case.history).await?;
                println!(
                    "{}",
                    serde_json::json!({"id":case.id,"attempt":attempt,"action":action})
                );
            }
        }
        return Ok(());
    }
    if args.len() == 1 && args[0] == "models" {
        for id in app.catalog().await? {
            println!("{id}");
        }
        return Ok(());
    }
    app.initialize().await?;
    match args.first().map(String::as_str) {
        None | Some("serve") if args.len() <= 1 => {
            let addr = env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into());
            let listener = tokio::net::TcpListener::bind(&addr).await?;
            println!("Listening on http://{addr}");
            axum::serve(listener, api::router(app))
                .with_graceful_shutdown(async {
                    let _ = tokio::signal::ctrl_c().await;
                })
                .await?;
        }
        Some("ingest") if args.len() == 2 => {
            let path = Path::new(&args[1]);
            let name = path
                .file_name()
                .context("Missing filename")?
                .to_string_lossy();
            if tokio::fs::metadata(path).await?.len() > documents::MAX_BYTES as u64 {
                bail!("Each file must be 10 MiB or smaller.");
            }
            let doc = app
                .ingest(name.into_owned(), tokio::fs::read(path).await?)
                .await?;
            println!("Indexed {} ({} chunks)", doc.name, doc.chunks);
        }
        Some("ask") if args.len() > 1 => {
            let mut words = &args[1..];
            let mut agentic = false;
            let mut scope = None;
            while let Some(flag) = words.first() {
                match flag.as_str() {
                    "--agent" => {
                        agentic = true;
                        words = &words[1..];
                    }
                    "--document" => {
                        scope = Some(words.get(1).context("Missing document ID")?.parse()?);
                        words = &words[2..];
                    }
                    _ => break,
                }
            }
            let question = words.join(" ");
            let reply = if agentic {
                app.investigate(&question, scope, |step| {
                    eprintln!("{}", serde_json::json!(step));
                })
                .await?
                .answer
            } else {
                app.ask(question, scope).await?
            };
            println!("{}", reply.answer);
            for hit in &reply.retrieved {
                println!(
                    "\nUnverified search result: {} · {}\n{}",
                    hit.document.name,
                    hit.location(),
                    hit.text
                );
            }
            for (i, p) in reply.sources.iter().enumerate() {
                println!(
                    "\n[{}] {} · {}\n{}",
                    i + 1,
                    p.document.name,
                    p.location(),
                    p.text
                );
            }
        }
        Some("list") if args.len() == 1 => {
            for doc in app.list().await? {
                println!("{}  {} ({} chunks)", doc.id, doc.name, doc.chunks);
            }
        }
        _ => bail!("{usage}"),
    }
    Ok(())
}

#[cfg(test)]
mod tests;
