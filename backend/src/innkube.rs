use crate::{App, AppError, Result, send};
use serde::{Deserialize, Serialize};

pub const BASE: &str = "https://llms.innkube.fim.uni-passau.de";
pub const DEFAULT_CHAT: &str = "qwen4-35b-a3b";
pub const EMBEDDING: &str = "octen-embedding-8b";
pub const RERANKER: &str = "qwen3-reranker-4b";

#[derive(Deserialize)]
struct Catalog {
    data: Vec<Model>,
}

#[derive(Deserialize)]
struct Model {
    id: String,
}

#[derive(Serialize)]
pub struct Models {
    pub chat: String,
    pub embedding: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reranker: Option<String>,
}

fn resolve(available: &[String], name: &str) -> Option<String> {
    // Prefer a literal ID, then accept the same model with a publisher prefix.
    available
        .iter()
        .find(|id| id.as_str() == name)
        .or_else(|| {
            available.iter().find(|id| {
                id.rsplit('/')
                    .next()
                    .is_some_and(|s| s.eq_ignore_ascii_case(name))
            })
        })
        .cloned()
}

impl App {
    pub async fn catalog(&self) -> Result<Vec<String>> {
        let request = self
            .http
            .get(format!("{}/models", self.gateway))
            .bearer_auth(&self.key);
        let catalog: Catalog = send(
            request,
            "Cannot list InnKube models. Check innkube_api and connectivity.",
        )
        .await?;
        Ok(catalog.data.into_iter().map(|model| model.id).collect())
    }

    pub async fn models(&self) -> Result<&Models> {
        self.models
            .get_or_try_init(|| async {
                let ids = self.catalog().await?;
                let chat = resolve(&ids, &self.chat_model).ok_or(AppError::Service(
                    "InnKube chat model unavailable. Run the models command and set INNKUBE_CHAT_MODEL.",
                ))?;
                let embedding = resolve(&ids, &self.embedding_model).ok_or(AppError::Service(
                    "InnKube embedding model unavailable. Run models and check the Octen deployment.",
                ))?;
                let reranker = self.reranker.as_deref().map(|name| {
                    resolve(&ids, name).ok_or(AppError::Service(
                        "Reranker unavailable. Check INNKUBE_RERANK_MODEL or set it to off for vector search.",
                    ))
                }).transpose()?;
                Ok(Models { chat, embedding, reranker })
            })
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_publisher_prefix_and_case() {
        let ids = vec!["Octen/Octen-Embedding-8B".into()];
        assert_eq!(resolve(&ids, "octen-embedding-8b"), Some(ids[0].clone()));
        assert!(resolve(&ids, "other-model").is_none());
    }
}
