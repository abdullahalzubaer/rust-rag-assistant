use crate::{App, AppError, Result, send};
use serde::Deserialize;

pub const BASE: &str = "https://hub.nhr.fau.de/api/llmgw/v1";

#[derive(Deserialize)]
struct Catalog {
    data: Vec<Model>,
}

#[derive(Deserialize)]
struct Model {
    id: String,
}

pub struct Models {
    pub chat: String,
    pub embedding: String,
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
            "Cannot list FAU models. Check nhr_fau_api and connectivity.",
        )
        .await?;
        Ok(catalog.data.into_iter().map(|model| model.id).collect())
    }

    pub async fn models(&self) -> Result<&Models> {
        self.models
            .get_or_try_init(|| async {
                let ids = self.catalog().await?;
                let chat = resolve(&ids, &self.chat_model).ok_or(AppError::Service(
                    "FAU chat model unavailable. Run the models command and set FAU_CHAT_MODEL.",
                ))?;
                let embedding = resolve(&ids, &self.embedding_model).ok_or(AppError::Service(
                    "Qwen3-Embedding-4B unavailable. Run models and check FAU_EMBEDDING_MODEL.",
                ))?;
                Ok(Models { chat, embedding })
            })
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_publisher_prefix_and_case() {
        let ids = vec!["Qwen/Qwen3-Embedding-4B".into()];
        assert_eq!(resolve(&ids, "qwen3-embedding-4b"), Some(ids[0].clone()));
        assert!(resolve(&ids, "other-model").is_none());
    }
}
