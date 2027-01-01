use super::*;
use crate::{llm::Answer, tests::launch};
use axum::{
    Json, Router,
    routing::{get, post, put},
};
use serde_json::Value;
use std::sync::{Arc, Mutex};

#[tokio::test]
async fn distinguishes_truncation_schema_and_invalid_citations() {
    use crate::llm::{Draft, Message, grounded};
    TRACE
        .scope(RefCell::default(), async {
            for (text, label) in [
                (r#"{"answer":"private","#, "malformed_json"),
                (r#"{"answer":"private","citations":"1"}"#, "schema"),
            ] {
                let message: Message = serde_json::from_value(json!({"content":text})).unwrap();
                assert!(message.parse::<Draft>().is_err());
                assert_eq!(TRACE.with(|t| t.take()).failure, Some(label));
            }
            let draft = Draft {
                clarify: false,
                answer: "private".into(),
                citations: vec![1],
            };
            assert!(grounded(draft, &[]).is_err());
            assert_eq!(
                TRACE.with(|t| t.take()).failure,
                Some("citation_out_of_range")
            );
        })
        .await;
}

#[test]
fn benchmark_aliases_select_one_model_or_the_full_panel() {
    let panel = select_models("all").unwrap();
    assert_eq!(
        select_models("qwen").unwrap()[0].1,
        crate::innkube::DEFAULT_CHAT
    );
    assert!(select_models("gpt-oss").is_err());
    for (alias, id) in panel {
        assert_eq!(select_models(alias).unwrap(), &[(*alias, *id)]);
    }
    assert!(select_models("unknown").is_err());
}

#[test]
fn survey_has_ground_truth_and_fixed_corpus() {
    let suite = data::load(None, 0, usize::MAX).unwrap();
    assert_eq!((suite.documents.len(), suite.cases.len()), (20, 100));
    assert_eq!(
        suite.cases.iter().filter(|c| c.facts.is_empty()).count(),
        15
    );
    assert_eq!(
        suite
            .cases
            .iter()
            .map(|c| &c.question)
            .collect::<std::collections::HashSet<_>>()
            .len(),
        100
    );
    let slice = data::load(None, 1, 1).unwrap();
    assert_eq!(slice.documents, suite.documents);
    assert_eq!(slice.cases[0].id, "survey-002");
    assert!(data::load(None, 100, 1).is_err());
    assert!(data::load(None, 0, 0).is_err());
}

#[test]
fn both_ibm_formats_pool_contexts_without_answers_or_history() {
    let row = json!({"task_id":"q","input":[{"speaker":"user","text":"Which team?"}],
        "targets":[{"speaker":"agent","text":"REFERENCE ONLY"}],"Collection":"cloud",
        "Answerability":["ANSWERABLE"],"contexts":[{"document_id":"abc","text":"Source text."}]});
    let mut second = row.clone();
    second["task_id"] = json!("q2");
    second.as_object_mut().unwrap().remove("Answerability");
    second["answerability"] = json!(["UNANSWERABLE"]);
    second["contexts"] = json!([]);
    let mut followup = row.clone();
    followup["input"]
        .as_array_mut()
        .unwrap()
        .push(json!({"speaker":"agent","text":"History"}));
    followup["contexts"][0]["text"] = json!("Private history");
    let suite = data::mtrag(&format!("{row}\n{second}\n{followup}")).unwrap();
    assert_eq!(
        suite.documents,
        BTreeMap::from([("cloud/abc".into(), "Source text.".into())])
    );
    assert_eq!(suite.cases.len(), 2);
    assert!(suite.cases[1].facts.is_empty());
    assert!(
        score::score(&suite.cases[1], true, &Answer::insufficient(), &[])
            .passed
            .unwrap()
    );
}

fn app(base: &str) -> App {
    App {
        http: reqwest::Client::new(),
        key: "test".into(),
        chat_model: "mock".into(),
        embedding_model: "mock".into(),
        reranker: None,
        models: tokio::sync::OnceCell::new(),
        collection: format!("{base}/collections/library"),
        gateway: base.into(),
        uploads: tokio::sync::Semaphore::new(1),
    }
}

#[tokio::test]
async fn setup_failure_deletes_only_our_collection() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    let handler = move |uri: axum::http::Uri| async move {
        log.lock().unwrap().push(uri.path().to_string());
        Json(json!({"result":true}))
    };
    let base =
        launch(Router::new().route("/collections/{name}", put(handler.clone()).delete(handler)))
            .await;
    let suite = data::load(None, 0, 1).unwrap();
    assert!(isolated(app(&base), &suite, false, Some(3)).await.is_err());
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert!(seen[0].starts_with("/collections/folio_eval_"));
    assert_eq!(seen[0], seen[1]);
}

#[tokio::test]
async fn second_search_recovers_missing_locker_and_traces_stay_local() {
    let suite = data::load(None, 1, 1).unwrap();
    let case = &suite.cases[0];
    let mut docs = vec![];
    for name in ["field-notes.txt", "survey-roster.txt"] {
        docs.push(json!({"id":Uuid::new_v4(),"name":name,"chunks":1,"chunk":1,"text":suite.documents[name]}));
    }
    let base=launch(Router::new()
        .route("/models",get(||async{Json(json!({"data":[{"id":"mock"}]}))}))
        .route("/embeddings",post(|Json(b):Json<Value>|async move{
            assert_eq!(b["cache"]["no-cache"],true);
            let value=if b["input"][0].as_str().unwrap().contains("Mira"){1.0}else{0.0};
            Json(json!({"data":[{"index":0,"embedding":vec![value;DIMENSIONS]}],"usage":{"total_tokens":8}}))
        }))
        .route("/collections/library/points/query",post(move |Json(b):Json<Value>|{
            let second = b["query"][0] == 1.0;
            assert_eq!(b["limit"], if second { 3 } else { 5 });
            let doc=docs[usize::from(second)].clone();
            async move {Json(json!({"result":{"points":[{"payload":doc}]}}))}
        }))
        .route("/chat/completions",post(|Json(b):Json<Value>|async move{
            assert_eq!(b["cache"]["no-cache"],true);
            let prompt=b["messages"][0]["content"].as_str().unwrap();
            let message=if prompt.starts_with("Plan"){
                json!({"content":json!({"queries":["sensor calibration"]}).to_string()})
            }else if prompt.starts_with("Check"){
                json!({"content":json!({"fit":"direct","supported":true}).to_string()})
            }else if b.get("tools").is_none(){
                json!({"content":json!({"answer":"","citations":[]}).to_string()})
            }else if b["messages"].as_array().unwrap().len()==2{
                json!({"tool_calls":[{"id":"1","type":"function","function":{"name":"search_documents","arguments":json!({"query":"Mira locker"}).to_string()}}]})
            }else{
                json!({"content":json!({"answer":"Mira, B-17","citations":[1,2]}).to_string()})
            };
            Json(json!({"choices":[{"message":message,"finish_reason":"stop"}],"usage":{"total_tokens":10}}))
        }))).await;
    let app = app(&base);
    let agent = trial(&app, case, None, Some(5), false).await;
    let quick = trial(&app, case, None, None, false).await;
    let a = agent.scores.unwrap();
    assert_eq!(a.first_recall, Some(0.5));
    assert_eq!(a.final_recall, Some(1.0));
    assert_eq!(a.passed, Some(true));
    assert_eq!(agent.trace.embedding_calls, 2);
    assert_eq!(agent.trace.chat_calls, 4);
    assert_eq!(quick.trace.reported_tokens, vec![Some(8), Some(10)]);
    assert_eq!(quick.scores.unwrap().passed, Some(false));
    assert!(matches!(quick.outcome, Outcome::Abstained));
}

#[tokio::test]
async fn rate_limit_is_an_error_and_never_an_abstention() {
    let base = launch(Router::new().route(
        "/models",
        get(|| async { axum::http::StatusCode::TOO_MANY_REQUESTS }),
    ))
    .await;
    let suite = data::load(None, 2, 1).unwrap();
    let result = trial(&app(&base), &suite.cases[0], None, None, false).await;
    assert!(matches!(result.outcome, Outcome::Error(_)));
    assert!(result.trace.rate_limited);
    assert!(result.scores.is_none());
}
