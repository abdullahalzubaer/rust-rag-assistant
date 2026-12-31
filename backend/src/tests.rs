// End-to-end HTTP test with in-process stand-ins for both external services.
use super::*;
use axum::{
    Json, Router,
    routing::{get, post, put},
};
use documents::Document;
use llm::Answer;
use serde_json::{Value, json};
use std::sync::Mutex;

async fn launch(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("http://{addr}")
}

#[tokio::test]
async fn upload_retrieve_cite_and_delete() {
    let saved = Arc::new(Mutex::new(Value::Null));
    let writer = saved.clone();
    let reader = saved.clone();
    let catalog = saved.clone();
    let delete_target = saved.clone();
    let services = Router::new()
        .route(
            "/models",
            get(|| async { Json(json!({"data":[{"id":"test"}]})) }),
        )
        .route(
            "/db/exists",
            get(|| async { Json(json!({"result":{"exists":true}})) }),
        )
        .route(
            "/embeddings",
            post(|| async {
                let vector = vec![0.1_f32; embeddings::DIMENSIONS];
                Json(json!({"data":[{"index":0, "embedding":vector}]}))
            }),
        )
        .route(
            "/db/points",
            put(move |Json(body): Json<Value>| async move {
                *writer.lock().unwrap() = body["points"][0]["payload"].clone();
                Json(json!({"result":{"status":"completed"}}))
            }),
        )
        .route(
            "/db/points/scroll",
            post(move || async move {
                let doc = catalog.lock().unwrap().clone();
                Json(json!({"result":{"points":[{"payload":doc}]}}))
            }),
        )
        .route(
            "/db/points/query",
            post(move |Json(body): Json<Value>| async move {
                let doc = reader.lock().unwrap().clone();
                assert_eq!(body["filter"]["must"][0]["match"]["value"], doc["id"]);
                assert_eq!(
                    body["query"].as_array().unwrap().len(),
                    embeddings::DIMENSIONS
                );
                Json(json!({"result":{"points":[{"payload":doc}]}}))
            }),
        )
        .route(
            "/chat/completions",
            post(|Json(body): Json<Value>| async move {
                assert!(
                    body["messages"][1]["content"]
                        .as_str()
                        .unwrap()
                        .contains("Lake Superior")
                );
                let text = json!({"answer":"Superior", "citations":[1,1]}).to_string();
                Json(json!({"choices":[{"message":{"content":text},"finish_reason":"stop"}]}))
            }),
        )
        .route(
            "/db/points/delete",
            post(move |Json(body): Json<Value>| async move {
                let mut doc = delete_target.lock().unwrap();
                assert_eq!(body["filter"]["must"][0]["match"]["value"], doc["id"]);
                *doc = Value::Null;
                Json(json!({"result":true}))
            }),
        );
    let mock = launch(services).await;
    let client = Client::new();
    let app = Arc::new(App {
        http: client.clone(),
        key: "test".into(),
        chat_model: "test".into(),
        embedding_model: "test".into(),
        models: tokio::sync::OnceCell::new(),
        collection: format!("{mock}/db"),
        gateway: mock,
        uploads: Semaphore::new(1),
    });
    app.initialize().await.unwrap();
    let base = launch(api::router(app)).await;
    let docs = format!("{base}/api/documents");
    let upload = client.post(&docs)
        .header("Content-Type", "multipart/form-data; boundary=example")
        .body("--example\r\nContent-Disposition: form-data; name=\"file\"; filename=\"lake.txt\"\r\n\r\nLake Superior\r\n--example--\r\n")
        .send().await.unwrap();
    assert_eq!(upload.status(), 201);
    let doc: Document = upload.json().await.unwrap();
    let list: Vec<Document> = client
        .get(&docs)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(list[0].id, doc.id);
    let reply: Answer = client
        .post(format!("{base}/api/chat"))
        .json(&json!({"question":"Which lake?", "document_id":doc.id}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(reply.answer, "Superior");
    assert_eq!(reply.sources.len(), 1);
    assert_eq!(reply.sources[0].text, "Lake Superior");
    assert_eq!(reply.sources[0].document.name, "lake.txt");
    let deleted = client
        .delete(format!("{docs}/{}", doc.id))
        .send()
        .await
        .unwrap();
    assert_eq!(deleted.status(), 204);
    assert!(saved.lock().unwrap().is_null());
}

mod agent_flow {
    use super::*;
    use std::collections::VecDeque;
    use uuid::Uuid;

    fn content(value: Value) -> Value {
        json!({"message":{"content":value.to_string()},"finish_reason":"stop"})
    }

    fn call(name: &str, args: Value) -> Value {
        json!({"id":"call-1","type":"function","function":{"name":name,"arguments":args.to_string()}})
    }

    fn tools(calls: Vec<Value>) -> Value {
        json!({"message":{"tool_calls":calls},"finish_reason":"tool_calls"})
    }

    struct Fixture {
        base: String,
        doc: Uuid,
        requests: Arc<Mutex<Vec<Value>>>,
    }

    impl Fixture {
        async fn start(script: Vec<Value>) -> Self {
            let doc = Uuid::new_v4();
            let requests = Arc::new(Mutex::new(Vec::new()));
            let history = requests.clone();
            let replies = Arc::new(Mutex::new(VecDeque::from(script)));
            let services = Router::new()
                .route("/models",get(||async {Json(json!({"data":[{"id":"test"}]}))}))
                .route("/embeddings",post(||async {
                    let vector=vec![0.1_f32;embeddings::DIMENSIONS];
                    Json(json!({"data":[{"index":0,"embedding":vector}]}))
                }))
                .route("/db/points/query",post(move |Json(body):Json<Value>| async move {
                    assert_eq!(body["filter"]["must"][0]["match"]["value"],json!(doc));
                    assert_eq!(body["limit"],3);
                    let hit=json!({"payload":{"id":doc,"name":"survey.txt","chunk":1,"chunks":2,"text":"Project Lake"}});
                    let other=json!({"payload":{"id":Uuid::new_v4(),"name":"outside.txt","chunk":1,"chunks":1,"text":"out of scope"}});
                    Json(json!({"result":{"points":[hit,hit,other]}}))
                }))
                .route("/db/points/scroll",post(move |Json(body):Json<Value>| async move {
                    assert_eq!(body["filter"]["must"][0]["match"]["value"],json!(doc));
                    assert_eq!(body["filter"]["must"][1]["match"]["any"],json!([2]));
                    Json(json!({"result":{"points":[{"payload":{"id":doc,"name":"survey.txt","chunk":2,"chunks":2,"text":"Mira leads it."}}]}}))
                }))
                .route("/chat/completions",post(move |Json(body): Json<Value>| async move {
                    assert!(!body.to_string().contains("out of scope"));
                    history.lock().unwrap().push(body);
                    let next=replies.lock().unwrap().pop_front().expect("unexpected model call");
                    Json(json!({"choices":[next]}))
                }));
            let mock = launch(services).await;
            let app = Arc::new(App {
                http: Client::new(),
                key: "test".into(),
                chat_model: "test".into(),
                embedding_model: "test".into(),
                models: tokio::sync::OnceCell::new(),
                collection: format!("{mock}/db"),
                gateway: mock,
                uploads: Semaphore::new(1),
            });
            Self {
                base: launch(api::router(app)).await,
                doc,
                requests,
            }
        }

        async fn ask(&self, suffix: &str) -> reqwest::Response {
            Client::new().post(format!("{}/api/chat{suffix}",self.base))
                .json(&json!({"question":"Who leads Project Lake?","mode":"agent","document_id":self.doc}))
                .send().await.unwrap()
        }
    }

    #[tokio::test]
    async fn streams_scoped_tool_results_and_checks_only_citations() {
        let f = Fixture::start(vec![
            content(json!({"queries":["Project Lake","project lake"]})),
            tools(vec![call("read_context", json!({"passage":1}))]),
            content(json!({"answer":"Mira","citations":[2,2]})),
            content(json!({"supported":true})),
        ])
        .await;
        let response = f.ask("/stream").await;
        assert_eq!(response.headers()["content-type"], "application/x-ndjson");
        let text = response.text().await.unwrap();
        let events: Vec<Value> = text
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        let report = &events.last().unwrap()["result"];
        assert_eq!(events[0]["step"]["type"], "plan");
        assert_eq!(events[1]["step"]["added"], 1);
        assert_eq!(events[2]["step"]["type"], "context");
        assert_eq!(events[3]["step"]["supported"], true);
        assert_eq!(events.len(), 5);
        assert_eq!(report["verified"], true);
        assert_eq!(report["sources"].as_array().unwrap().len(), 1);
        assert_eq!(report["sources"][0]["chunk"], 2);
        let requests = f.requests.lock().unwrap();
        let message = requests[2]["messages"].as_array().unwrap().last().unwrap();
        assert_eq!(message["role"], "tool");
        assert_eq!(message["tool_call_id"], "call-1");
        assert!(
            message["content"]
                .as_str()
                .unwrap()
                .contains("Mira leads it.")
        );
        let review: Value =
            serde_json::from_str(requests[3]["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(review["passages"].as_array().unwrap().len(), 1);
        assert_eq!(review["passages"][0]["chunk"], 2);
        assert!(requests[3].get("tools").is_none());
    }

    #[tokio::test]
    async fn limits_parallel_tools_then_revises_and_withholds_failed_drafts() {
        let f = Fixture::start(vec![
            content(json!({"queries":["A"]})),
            tools(vec![
                call("search_documents", json!({"query":"B"})),
                call("search_documents", json!({"query":"C"})),
                call("search_documents", json!({"query":"D"})),
            ]),
            content(json!({"answer":"Wrong","citations":[1]})),
            content(json!({"supported":false,"search_query":"E"})),
            content(json!({"answer":"Still wrong","citations":[1]})),
            content(json!({"supported":false,"search_query":"F"})),
        ])
        .await;
        let report: Value = f.ask("").await.json().await.unwrap();
        assert_eq!(report["verified"], false);
        assert_eq!(report["sources"], json!([]));
        assert!(!report.to_string().to_lowercase().contains("wrong"));
        let queries: Vec<_> = report["steps"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| s["query"].as_str())
            .collect();
        assert_eq!(queries, vec!["A", "B", "C", "E"]);
        assert_eq!(f.requests.lock().unwrap().len(), 6);
    }

    #[tokio::test]
    async fn invalid_calls_never_override_scope_or_invoke_other_tools() {
        for invalid in [
            call("delete", json!({})),
            call("read_context", json!({"passage":0})),
            call(
                "search_documents",
                json!({"query":"hi","document_id":Uuid::new_v4()}),
            ),
        ] {
            let f = Fixture::start(vec![
                content(json!({"queries":["A"]})),
                tools(vec![invalid]),
            ])
            .await;
            assert_eq!(f.ask("").await.status(), 502);
            assert_eq!(f.requests.lock().unwrap().len(), 2);
        }
    }

    #[tokio::test]
    async fn malformed_verification_fails_closed_in_stream() {
        let f = Fixture::start(vec![
            content(json!({"queries":["lake"]})),
            content(json!({"answer":"unreviewed draft","citations":[1]})),
            content(json!({"supported":"maybe"})),
        ])
        .await;
        let text = f.ask("/stream").await.text().await.unwrap();
        let last: Value = serde_json::from_str(text.lines().last().unwrap()).unwrap();
        assert_eq!(last["event"], "error");
        assert!(!text.contains("unreviewed draft"));
        assert!(!text.contains("survey.txt"));
    }

    #[tokio::test]
    async fn uncited_answers_are_withheld_without_an_extra_model_request() {
        let f = Fixture::start(vec![
            content(json!({"queries":["lake"]})),
            content(json!({"answer":"guess","citations":[]})),
        ])
        .await;
        let report: Value = f.ask("").await.json().await.unwrap();
        assert_eq!(report["verified"], false);
        assert_eq!(report["sources"], json!([]));
        assert!(!report.to_string().contains("guess"));
        assert_eq!(f.requests.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn revised_draft_must_pass_a_second_check() {
        let f = Fixture::start(vec![
            content(json!({"queries":["lake"]})),
            content(json!({"answer":"Original","citations":[1]})),
            content(json!({"supported":false,"search_query":"lake lead"})),
            content(json!({"answer":"Revised","citations":[1]})),
            content(json!({"supported":true})),
        ])
        .await;
        let report: Value = f.ask("").await.json().await.unwrap();
        assert_eq!(report["verified"], true);
        assert_eq!(report["answer"], "Revised");
        assert!(!report.to_string().contains("Original"));
    }
}
