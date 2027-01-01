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

pub(crate) async fn launch(router: Router) -> String {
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
            get(|| async {
                Json(json!({"data":[{"id":"publisher/Chat"},{"id":"Embed"},{"id":"unused"}]}))
            }),
        )
        .route(
            "/db/exists",
            get(|| async { Json(json!({"result":{"exists":true}})) }),
        )
        .route(
            "/embeddings",
            post(|Json(body): Json<Value>| async move {
                assert_eq!(body["model"], "Embed");
                assert_eq!(body["cache"]["no-cache"], true);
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
                assert_eq!(body["model"], "publisher/Chat");
                assert_eq!(body["cache"]["no-cache"], true);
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
        chat_model: "chat".into(),
        embedding_model: "embed".into(),
        reranker: None,
        models: tokio::sync::OnceCell::new(),
        collection: format!("{mock}/db"),
        gateway: mock,
        uploads: Semaphore::new(1),
    });
    app.initialize().await.unwrap();
    let base = launch(api::router(app)).await;
    let models = client
        .get(format!("{base}/api/models"))
        .send()
        .await
        .unwrap();
    assert_eq!(models.headers()["cache-control"], "no-store");
    assert_eq!(
        models.json::<Value>().await.unwrap(),
        json!({"chat":"publisher/Chat","embedding":"Embed"})
    );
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
                    assert!(matches!(body["limit"].as_u64(),Some(3|5)));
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
                    assert_eq!(body["cache"]["no-cache"],true);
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
                reranker: None,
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
            self.ask_question(suffix, "Who leads Project Lake?").await
        }

        async fn ask_question(&self, suffix: &str, question: &str) -> reqwest::Response {
            Client::new()
                .post(format!("{}/api/chat{suffix}", self.base))
                .json(&json!({"question":question,"mode":"agent","document_id":self.doc}))
                .send()
                .await
                .unwrap()
        }
    }

    #[tokio::test]
    async fn dialogue_actions_skip_retrieval() {
        for action in [json!({"repeat":1}), json!({"clarify":"Which project?"})] {
            let f = Fixture::start(vec![content(action.clone())]).await;
            let response = Client::new()
                .post(format!("{}/api/chat/stream", f.base))
                .json(&json!({"question":"That one?", "document_id":f.doc,
                "history":[{"question":"Who leads Project Lake?", "document_id":f.doc}]}))
                .send()
                .await
                .unwrap()
                .text()
                .await
                .unwrap();
            let event: Value = serde_json::from_str(response.trim()).unwrap();
            assert_eq!(event["event"], "answer");
            if action.get("repeat").is_some() {
                assert_eq!(event["result"], action);
            } else {
                assert_eq!(event["result"]["steps"][0]["type"], "clarify");
                assert_eq!(event["result"]["answer"], "Which project?");
            }
            assert_eq!(f.requests.lock().unwrap().len(), 1);
        }
    }

    #[tokio::test]
    async fn resolve_followups_before_scoped_search() {
        for suffix in ["", "/stream"] {
            let question = "Who leads Project Lake?";
            let mut replies = vec![content(json!({"question":question}))];
            if !suffix.is_empty() {
                replies.push(content(json!({"queries":["lake"]})));
            }
            replies.push(content(json!({"answer":"Mira","citations":[1]})));
            if !suffix.is_empty() {
                replies.push(content(json!({"fit":"direct","supported":true})));
            }
            let f = Fixture::start(replies).await;
            let response = Client::new()
                .post(format!("{}/api/chat{suffix}", f.base))
                .json(&json!({"question":"Lake","document_id":f.doc,
                "history":[{"question":"Who leads the project?", "document_id":f.doc,
                "clarification_requested":true}]}))
                .send()
                .await
                .unwrap()
                .error_for_status()
                .unwrap()
                .text()
                .await
                .unwrap();
            let event: Value = serde_json::from_str(response.lines().last().unwrap()).unwrap();
            let result = event.get("result").unwrap_or(&event);
            assert_eq!(result["resolved_question"], question);
            assert_eq!(result["sources"][0]["id"], json!(f.doc));
            let requests = f.requests.lock().unwrap();
            assert!(requests[0].to_string().contains("Who leads the project?"));
            assert!(requests[1].to_string().contains(question));
        }
    }

    #[tokio::test]
    async fn reject_history_from_other_documents_before_model_calls() {
        let f = Fixture::start(vec![]).await;
        let response = Client::new()
            .post(format!("{}/api/chat", f.base))
            .json(&json!({"question":"More?", "document_id":f.doc,
            "history":[{"question":"Earlier?", "document_id":null}]}))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 400);
        assert!(f.requests.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn supported_but_ambiguous_draft_requests_clarification_without_disclosing_it() {
        let f = Fixture::start(vec![
            content(json!({"queries":["lake"]})),
            content(json!({"answer":"private draft","citations":[1]})),
            content(json!({"fit":"ambiguous","supported":true,"search_query":"irrelevant"})),
        ])
        .await;
        let text = f
            .ask_question("/stream", "Can you summarize the types of services?")
            .await
            .text()
            .await
            .unwrap();
        let report: Value = serde_json::from_str(text.lines().last().unwrap()).unwrap();
        assert_eq!(report["result"]["verified"], false);
        assert_eq!(report["result"]["sources"], json!([]));
        assert!(
            report["result"]["answer"]
                .as_str()
                .unwrap()
                .ends_with("question.")
        );
        assert_eq!(report["result"]["steps"][2]["type"], "clarify");
        assert!(!text.contains("private draft"));
        assert!(!text.contains("irrelevant"));
        let requests = f.requests.lock().unwrap();
        assert_eq!(requests.len(), 3);
        let review: Value =
            serde_json::from_str(requests[2]["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(
            review["question"],
            "Can you summarize the types of services?"
        );
        assert!(
            requests[2]["messages"][0]["content"]
                .as_str()
                .unwrap()
                .contains("ambiguous")
        );
    }

    #[tokio::test]
    async fn cited_off_topic_answer_is_revised_once_and_checked_again() {
        let f = Fixture::start(vec![
            content(json!({"queries":["Project Lake"]})),
            content(json!({"answer":"Wrong topic","citations":[1]})),
            content(json!({"fit":"off_topic","supported":true,"search_query":"Lake lead"})),
            content(json!({"answer":"Mira","citations":[1]})),
            content(json!({"fit":"direct","supported":true})),
        ])
        .await;
        let report: Value = f.ask("").await.json().await.unwrap();
        assert_eq!(report["verified"], true);
        assert_eq!(report["answer"], "Mira");
        assert_eq!(report["steps"][2]["supported"], false);
        assert!(!report.to_string().contains("Wrong topic"));
        assert_eq!(f.requests.lock().unwrap().len(), 5);
    }

    #[tokio::test]
    async fn never_accept_a_legacy_support_only_verdict() {
        let f = Fixture::start(vec![
            content(json!({"queries":["lake"]})),
            content(json!({"answer":"private draft","citations":[1]})),
            content(json!({"supported":true})),
        ])
        .await;
        let response = f.ask("").await;
        assert!(response.status().is_server_error());
        assert!(!response.text().await.unwrap().contains("private draft"));
    }

    #[tokio::test]
    async fn planner_asks_for_the_missing_detail_before_search() {
        let f = Fixture::start(vec![content(json!({"clarification":"Which project?"}))]).await;
        let response = Client::new()
            .post(format!("{}/api/chat/stream", f.base))
            .json(&json!({"question":"Who leads it?","mode":"agent"}))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        let event: Value = serde_json::from_str(response.lines().last().unwrap()).unwrap();
        let result = &event["result"];
        assert_eq!(result["answer"], "Which project?");
        assert_eq!(result["steps"], json!([{"type":"clarify"}]));
        assert_eq!(result["sources"], json!([]));
        assert_eq!(f.requests.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn draft_can_clarify_without_a_verifier_call() {
        let f = Fixture::start(vec![
            content(json!({"queries":["ambiguous"]})),
            content(json!({"answer":"","citations":[],"clarify":true})),
        ])
        .await;
        let report: Value = f.ask("").await.json().await.unwrap();
        assert_eq!(report["steps"][2]["type"], "clarify");
        assert_eq!(report["verified"], false);
        assert_eq!(report["sources"], json!([]));
        assert!(report.get("retrieved").is_none());
        assert_eq!(f.requests.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn streams_scoped_tool_results_and_checks_only_citations() {
        let f = Fixture::start(vec![
            content(json!({"queries":["Project Lake","project lake"]})),
            tools(vec![call("read_context", json!({"passage":1}))]),
            content(json!({"answer":"Mira","citations":[2,2]})),
            content(json!({"fit":"direct","supported":true})),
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
            content(json!({"fit":"direct","supported":false,"search_query":"E"})),
            content(json!({"answer":"Still wrong","citations":[1]})),
            content(json!({"fit":"direct","supported":false,"search_query":"F"})),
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
    async fn agent_recovers_once_without_replaying_searches() {
        let plan = content(json!({"queries":["lake"]}));
        let draft = content(json!({"answer":"Lake","citations":[1]}));
        let verified = content(json!({"fit":"direct","supported":true}));
        for stage in 0..3 {
            let mut replies = vec![plan.clone(), draft.clone(), verified.clone()];
            replies.insert(
                stage,
                json!({"message":{"content":"{"},"finish_reason":"stop"}),
            );
            let f = Fixture::start(replies).await;
            let report: Value = f.ask("").await.json().await.unwrap();
            assert_eq!(report["verified"], true);
            assert_eq!(f.requests.lock().unwrap().len(), 4);
        }
        let f = Fixture::start(vec![
            plan,
            content(json!({"answer":"wrong","citations":[999]})),
            draft,
            verified,
        ])
        .await;
        let report: Value = f.ask("").await.json().await.unwrap();
        assert_eq!(report["answer"], "Lake");
        assert_eq!(report["verified"], true);
    }

    #[tokio::test]
    async fn malformed_verification_fails_closed_in_stream() {
        let f = Fixture::start(vec![
            content(json!({"queries":["lake"]})),
            content(json!({"answer":"unreviewed draft","citations":[1]})),
            content(json!({"supported":"maybe"})),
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
        assert_eq!(report["retrieved"].as_array().unwrap().len(), 1);
        assert_eq!(report["retrieved"][0]["id"], json!(f.doc));
        assert!(!report.to_string().contains("guess"));
        assert_eq!(f.requests.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn revised_draft_must_pass_a_second_check() {
        let f = Fixture::start(vec![
            content(json!({"queries":["lake"]})),
            content(json!({"answer":"Original","citations":[1]})),
            content(json!({"fit":"direct","supported":false,"search_query":"lake lead"})),
            content(json!({"answer":"Revised","citations":[1]})),
            content(json!({"fit":"direct","supported":true})),
        ])
        .await;
        let report: Value = f.ask("").await.json().await.unwrap();
        assert_eq!(report["verified"], true);
        assert_eq!(report["answer"], "Revised");
        assert!(!report.to_string().contains("Original"));
    }
}
