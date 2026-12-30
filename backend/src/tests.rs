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
