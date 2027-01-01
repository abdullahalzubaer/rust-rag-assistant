use crate::{App, AppError, Result, send};
use serde::Deserialize;
use serde_json::json;

pub const DIMENSIONS: usize = 4096;

#[derive(Deserialize)]
struct Batch {
    data: Vec<Embedding>,
    usage: Option<crate::eval::Usage>,
}

#[derive(Deserialize)]
struct Embedding {
    index: usize,
    embedding: Vec<f32>,
}

impl App {
    pub async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        let models = self.models().await?;
        let request = self.innkube_request(
            "embeddings",
            json!({
                "model": models.embedding,
                "input": texts,
                "encoding_format": "float"
            }),
        );
        crate::eval::embedding_call();
        let mut batch: Batch = send(
            request,
            "Embedding failed. Check the InnKube API key and quota.",
        )
        .await?;
        crate::eval::usage(batch.usage);
        // Use the returned index to ensure each vector stays paired with its text.
        batch.data.sort_unstable_by_key(|row| row.index);
        if batch.data.len() != texts.len()
            || batch
                .data
                .iter()
                .enumerate()
                .any(|(i, row)| row.index != i || row.embedding.len() != DIMENSIONS)
        {
            return Err(AppError::Service("Unexpected InnKube embedding shape."));
        }
        Ok(batch.data.into_iter().map(|row| row.embedding).collect())
    }
}
