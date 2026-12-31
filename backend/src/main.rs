mod agent;
mod api;
mod chunking;
mod documents;
mod embeddings;
mod fau;
mod llm;
mod retrieval;

use anyhow::{Context, bail};
use reqwest::{Client, RequestBuilder};
use serde::de::DeserializeOwned;
use std::{env, path::Path, sync::Arc, time::Duration};
use tokio::sync::Semaphore;

#[derive(Debug, thiserror::Error)]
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
    models: tokio::sync::OnceCell<fau::Models>,
    collection: String,
    uploads: Semaphore,
}

impl App {
    fn from_env() -> anyhow::Result<Self> {
        let key = env::var("nhr_fau_api").context("Set nhr_fau_api in .env")?;
        if key.trim().is_empty() {
            bail!("Set nhr_fau_api in .env");
        }
        let qdrant = env::var("QDRANT_URL").unwrap_or_else(|_| "http://127.0.0.1:6333".into());
        Ok(Self {
            http: Client::builder()
                .connect_timeout(Duration::from_secs(5))
                .timeout(Duration::from_secs(90))
                .build()?,
            gateway: fau::BASE.into(),
            key,
            chat_model: env::var("FAU_CHAT_MODEL").unwrap_or_else(|_| "gpt-oss-120b".into()),
            embedding_model: env::var("FAU_EMBEDDING_MODEL")
                .unwrap_or_else(|_| "Qwen3-Embedding-4B".into()),
            models: tokio::sync::OnceCell::new(),
            collection: format!(
                "{}/collections/folio_qwen4b_v1",
                qdrant.trim_end_matches('/')
            ),
            uploads: Semaphore::new(2),
        })
    }

    fn fau_request(&self, endpoint: &str) -> RequestBuilder {
        self.http
            .post(format!("{}/{endpoint}", self.gateway))
            .bearer_auth(&self.key)
    }
}

// Never forward a provider's raw error body (which may contain private text) to the UI.
async fn send<T: DeserializeOwned>(request: RequestBuilder, message: &'static str) -> Result<T> {
    let response = request
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| {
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
    let usage = "Usage: rust-rag-assistant [serve | models | ingest <path> | ask [--agent] [--document UUID] <question> | list]";
    if matches!(args.first().map(String::as_str), Some("--help" | "-h")) {
        println!("{usage}");
        return Ok(());
    }
    let app = Arc::new(App::from_env()?);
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
            for (i, p) in reply.sources.iter().enumerate() {
                println!(
                    "\n[{}] {} · chunk {}\n{}",
                    i + 1,
                    p.document.name,
                    p.chunk,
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
