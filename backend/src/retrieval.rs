use crate::{
    App, Result,
    documents::{Document, Passage},
    embeddings::DIMENSIONS,
    send,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

const ERROR: &str = "Qdrant is unavailable or returned an error.";

#[derive(Deserialize)]
struct Response<T> {
    result: T,
}

#[derive(Deserialize)]
struct Page<T> {
    points: Vec<Point<T>>,
    next_page_offset: Option<Uuid>,
}

#[derive(Deserialize)]
struct Point<T> {
    payload: T,
}

fn document_filter(id: Uuid) -> Value {
    json!({"must": [{"key": "id", "match": {"value": id}}]})
}

impl App {
    pub async fn initialize(&self) -> Result<()> {
        #[derive(Deserialize)]
        struct Collection {
            exists: bool,
        }
        let check = self.http.get(format!("{}/exists", self.collection));
        let state: Response<Collection> = send(check, ERROR).await?;
        if !state.result.exists {
            let create = self.http.put(&self.collection).json(&json!({
                "vectors": {"size": DIMENSIONS, "distance": "Cosine"}
            }));
            send::<Value>(create, ERROR).await?;
        }
        Ok(())
    }

    pub async fn store(
        &self,
        doc: &Document,
        chunks: Vec<String>,
        vectors: Vec<Vec<f32>>,
    ) -> Result<()> {
        let points: Vec<_> = chunks
            .into_iter()
            .zip(vectors)
            .enumerate()
            .map(|(i, (text, vector))| {
                let payload = Passage {
                    document: doc.clone(),
                    chunk: i + 1,
                    text,
                };
                json!({"id": Uuid::new_v4(), "vector": vector, "payload": payload})
            })
            .collect();
        let request = self
            .http
            .put(format!("{}/points?wait=true", self.collection))
            .json(&json!({"points": points}));
        send::<Value>(request, ERROR).await?;
        Ok(())
    }

    pub async fn list(&self) -> Result<Vec<Document>> {
        // The first passage doubles as the document catalog entry.
        let mut documents = Vec::new();
        let mut offset = None::<Uuid>;
        loop {
            let mut body = json!({
                "filter": {"must": [{"key": "chunk", "match": {"value": 1}}]},
                "with_payload": ["id", "name", "chunks"],
                "with_vector": false,
                "limit": 100
            });
            if let Some(id) = offset {
                body["offset"] = json!(id);
            }
            let request = self
                .http
                .post(format!("{}/points/scroll", self.collection))
                .json(&body);
            let page: Response<Page<Document>> = send(request, ERROR).await?;
            documents.extend(page.result.points.into_iter().map(|p| p.payload));
            offset = page.result.next_page_offset;
            if offset.is_none() {
                break;
            }
        }
        documents.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        Ok(documents)
    }

    pub async fn delete(&self, id: Uuid) -> Result<()> {
        let request = self
            .http
            .post(format!("{}/points/delete?wait=true", self.collection))
            .json(&json!({"filter": document_filter(id)}));
        send::<Value>(request, ERROR).await?;
        Ok(())
    }

    pub async fn search(&self, vector: Vec<f32>, doc: Option<Uuid>) -> Result<Vec<Passage>> {
        let mut body = json!({"query": vector, "limit": 5, "with_payload": true});
        if let Some(id) = doc {
            body["filter"] = document_filter(id);
        }
        let request = self
            .http
            .post(format!("{}/points/query", self.collection))
            .json(&body);
        let matches: Response<Page<Passage>> = send(request, ERROR).await?;
        Ok(matches
            .result
            .points
            .into_iter()
            .map(|p| p.payload)
            .collect())
    }
}
