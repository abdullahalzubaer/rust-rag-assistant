//! Keep the model context small while giving exact matches a route into the candidate pool.
use crate::{App, AppError, Result, documents::Passage, send};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashSet;
use uuid::Uuid;

pub(crate) const POOL: usize = 30;
const KEYWORD_SLOTS: usize = 10;
const INVALID: AppError = AppError::Service("The reranker returned an invalid ordering.");

// Qdrant's unindexed text match is a substring search. Check full tokens locally
// so, for example, an identifier ending in 1 cannot match one ending in 10.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
}

fn keywords(query: &str) -> Vec<String> {
    let mut terms = Vec::new();
    for word in words(query) {
        let label =
            word.chars().any(|c| c.is_alphabetic()) && word.contains(|c: char| c.is_ascii_digit());
        if (!label && word.chars().count() < 4) || word.len() > 80 {
            continue;
        }
        let term = word.to_lowercase();
        if matches!(
            term.as_str(),
            "what"
                | "when"
                | "where"
                | "which"
                | "that"
                | "this"
                | "from"
                | "with"
                | "each"
                | "using"
                | "please"
                | "answer"
                | "document"
                | "passage"
                | "explain"
                | "summarize"
                | "main"
        ) {
            continue;
        }
        if !terms.contains(&term) {
            terms.push(term);
        }
    }
    terms.sort_by_key(|word| !word.contains(|c: char| c.is_ascii_digit()));
    terms.truncate(8);
    terms
}

fn candidates(mut dense: Vec<Passage>, lexical: Vec<Passage>, terms: &[String]) -> Vec<Passage> {
    let mut lexical: Vec<_> = lexical
        .into_iter()
        .filter_map(|hit| {
            let text = hit.text.to_lowercase();
            let tokens: HashSet<_> = words(&text).collect();
            let score: usize = terms
                .iter()
                .filter(|w| tokens.contains(w.as_str()))
                .map(|w| {
                    if w.contains(|c: char| c.is_ascii_digit()) {
                        3
                    } else {
                        1
                    }
                })
                .sum();
            (score > 0).then_some((score, hit))
        })
        .collect();
    lexical.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let mut seen = HashSet::new();
    let tail = dense.split_off(dense.len().min(POOL - KEYWORD_SLOTS));
    dense
        .into_iter()
        .chain(lexical.into_iter().map(|(_, hit)| hit))
        .chain(tail)
        .filter(|p| seen.insert((p.document.id, p.chunk)))
        .take(POOL)
        .collect()
}

#[derive(Deserialize)]
struct Ranking {
    results: Vec<Rank>,
    meta: Option<Meta>,
}

#[derive(Deserialize)]
struct Rank {
    index: usize,
    relevance_score: f64,
}

#[derive(Deserialize)]
struct Meta {
    tokens: Option<Tokens>,
}

#[derive(Deserialize)]
struct Tokens {
    input_tokens: Option<u64>,
}

fn select(pool: Vec<Passage>, mut ranks: Vec<Rank>, limit: usize) -> Result<Vec<Passage>> {
    let count = limit.min(pool.len());
    let mut seen = HashSet::new();
    if ranks.len() < count
        || ranks.len() > pool.len()
        || ranks.iter().any(|r| {
            r.index >= pool.len() || !r.relevance_score.is_finite() || !seen.insert(r.index)
        })
    {
        return Err(INVALID);
    }
    ranks.sort_by(|a, b| b.relevance_score.total_cmp(&a.relevance_score));
    // The provider supplies only positions. Pass original, scoped Qdrant records to the LLM.
    Ok(ranks
        .into_iter()
        .take(count)
        .map(|r| pool[r.index].clone())
        .collect())
}

impl App {
    pub async fn hybrid(
        &self,
        vector: Vec<f32>,
        scope: Option<Uuid>,
        query: &str,
        question: &str,
        model: &str,
        limit: usize,
    ) -> Result<Vec<Passage>> {
        let dense = self.search(vector.clone(), scope, POOL, &[]).await?;
        if dense.is_empty() {
            return Ok(dense);
        }
        let terms = keywords(&format!("{question} {query}"));
        let mut variants = Vec::new();
        for word in &terms {
            variants.push(word.clone());
            variants.push(word.to_uppercase());
            let mut letters = word.chars();
            if let Some(first) = letters.next() {
                variants.push(format!("{}{}", first.to_uppercase(), letters.as_str()));
            }
        }
        variants.sort();
        variants.dedup();
        let lexical = if variants.is_empty() {
            vec![]
        } else {
            self.search(vector, scope, POOL, &variants).await?
        };
        let pool = candidates(dense, lexical, &terms);
        crate::eval::candidates(&pool);
        if pool.len() < 2 {
            return Ok(pool);
        }
        let request = self.innkube_request(
            "rerank",
            json!({
                "model":model, "query":question,
                "documents":pool.iter().map(|p| &p.text).collect::<Vec<_>>(),
                "top_n":limit.min(pool.len())
            }),
        );
        crate::eval::rerank_call();
        let response: Ranking = send(
            request,
            "Passau could not rerank the passages. Check the reranker and quota.",
        )
        .await?;
        crate::eval::rerank_usage(
            response
                .meta
                .and_then(|m| m.tokens)
                .and_then(|u| u.input_tokens),
        );
        select(pool, response.results, limit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::documents::Document;

    fn passage(chunk: usize, text: &str) -> Passage {
        Passage {
            document: Document {
                id: Uuid::nil(),
                name: "mock.txt".into(),
                chunks: 54,
            },
            chunk,
            pages: None,
            text: text.into(),
        }
    }

    #[test]
    fn exact_identifiers_can_enter_from_outside_the_dense_pool() {
        let dense = (1..=POOL)
            .map(|id| passage(id, "an unrelated project"))
            .collect();
        let hits = vec![
            passage(31, "AB10 costs"),
            passage(4, "AB1 costs"),
            passage(42, "AB1 AB2 conclusions"),
        ];
        let pool = candidates(dense, hits, &keywords("Explain AB1 and AB2"));
        assert_eq!(pool.len(), POOL);
        assert!(pool.iter().any(|p| p.chunk == 42));
        assert_eq!(pool.iter().filter(|p| p.chunk == 4).count(), 1);
        assert!(!pool.iter().any(|p| p.chunk == 31));
    }

    #[test]
    fn bad_ranking_indices_never_become_citations() {
        let make = |i| Rank {
            index: i,
            relevance_score: 1.0,
        };
        for ranks in [
            vec![make(0), make(0)],
            vec![make(0), make(2)],
            vec![make(0)],
        ] {
            assert!(select(vec![passage(1, "a"), passage(2, "b")], ranks, 2).is_err())
        }
    }

    #[tokio::test]
    async fn scoped_hybrid_search_filters_before_reranking_and_keeps_real_chunks() {
        use axum::{Json, Router, routing::post};
        use serde_json::Value;
        let mock = crate::tests::launch(Router::new()
            .route("/db/points/query",post(|Json(b):Json<Value>|async move{
                assert_eq!(b["filter"]["must"][0]["match"]["value"],json!(Uuid::nil()));
                let mut foreign=passage(7,"private");
                foreign.document.id=Uuid::new_v4();
                let hit=if b["filter"]["should"].is_array(){passage(32,"AB1 conclusion")}else{passage(6,"background")};
                Json(json!({"result":{"points":[{"payload":foreign},{"payload":hit}]}}))
            }))
            .route("/rerank",post(|Json(b):Json<Value>|async move{
                assert_eq!(b["query"],"Find AB1");
                assert_eq!(b["cache"]["no-cache"],true);
                assert_eq!(b["documents"],json!(["background","AB1 conclusion"]));
                assert_eq!(b["top_n"],1);
                Json(json!({"results":[{"index":1,"relevance_score":0.9,"document":{"text":"fake"}}]}))
            }))).await;
        let app = App {
            http: reqwest::Client::new(),
            gateway: mock.clone(),
            key: "test".into(),
            collection: format!("{mock}/db"),
            uploads: tokio::sync::Semaphore::new(1),
            chat_model: "test".into(),
            embedding_model: "test".into(),
            reranker: Some("rerank".into()),
            models: tokio::sync::OnceCell::new(),
        };
        let hits = app
            .hybrid(
                vec![0.1],
                Some(Uuid::nil()),
                "a planned query",
                "Find AB1",
                "rerank",
                1,
            )
            .await
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].chunk, 32);
        assert_eq!(hits[0].text, "AB1 conclusion");
    }
}
