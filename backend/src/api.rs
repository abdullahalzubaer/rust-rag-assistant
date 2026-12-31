use crate::{
    App, AppError, Result,
    documents::{Document, MAX_BYTES},
    llm,
};
use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Multipart, Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use uuid::Uuid;

type Shared = State<Arc<App>>;

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = match self {
            Self::Invalid(_) => StatusCode::BAD_REQUEST,
            Self::Service(_) => StatusCode::BAD_GATEWAY,
        };
        (status, Json(json!({"error": self.to_string()}))).into_response()
    }
}

pub fn router(app: Arc<App>) -> Router {
    Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .route(
            "/api/documents",
            get(list)
                .post(upload)
                .layer(DefaultBodyLimit::max(MAX_BYTES + 64 * 1024)),
        )
        .route("/api/documents/{id}", delete(remove))
        .route("/api/chat", post(ask))
        .route("/api/chat/stream", post(stream_agent))
        .with_state(app)
}

async fn list(State(app): Shared) -> Result<Json<Vec<Document>>> {
    Ok(Json(app.list().await?))
}

async fn upload(State(app): Shared, mut form: Multipart) -> Result<(StatusCode, Json<Document>)> {
    let _permit = app
        .uploads
        .acquire()
        .await
        .map_err(|_| AppError::Service("Uploads temporarily unavailable."))?;
    const BAD_FILE: AppError = AppError::Invalid("Send one file under 10 MiB in the file field.");
    let field = form
        .next_field()
        .await
        .map_err(|_| BAD_FILE)?
        .ok_or(BAD_FILE)?;
    if field.name() != Some("file") {
        return Err(BAD_FILE);
    }
    let name = field.file_name().ok_or(BAD_FILE)?.to_owned();
    let data = field.bytes().await.map_err(|_| BAD_FILE)?;
    if data.len() > MAX_BYTES || form.next_field().await.map_err(|_| BAD_FILE)?.is_some() {
        return Err(BAD_FILE);
    }
    let document = app.ingest(name, data.to_vec()).await?;
    Ok((StatusCode::CREATED, Json(document)))
}

async fn remove(State(app): Shared, Path(id): Path<Uuid>) -> Result<StatusCode> {
    app.delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Question {
    question: String,
    document_id: Option<Uuid>,
    #[serde(default)]
    mode: Option<Mode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Quick,
    Agent,
}

async fn ask(State(app): Shared, Json(input): Json<Question>) -> Result<Json<Value>> {
    let response = match input.mode.unwrap_or(Mode::Quick) {
        Mode::Quick => json!(app.ask(input.question, input.document_id).await?),
        Mode::Agent => json!(
            app.investigate(&input.question, input.document_id, |_| {})
                .await?
        ),
    };
    Ok(Json(response))
}

// Each line is a complete JSON event. Drafts never leave the backend before review.
async fn stream_agent(State(app): Shared, Json(input): Json<Question>) -> Result<Response> {
    llm::question_text(&input.question)?;
    if matches!(input.mode, Some(Mode::Quick)) {
        return Err(AppError::Invalid("Streaming requires agent mode."));
    }
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Value>();
    tokio::spawn(async move {
        let run = app.investigate(&input.question, input.document_id, |step| {
            let _ = tx.send(json!({"event":"step","step":step}));
        });
        tokio::select! {
            // Dropping the run cancels outstanding requests when the browser disconnects.
            _ = tx.closed() => (),
            result = run => {
                let event = match result {
                    Ok(report) => json!({"event":"answer","result":report}),
                    Err(error) => json!({"event":"error","error":error.to_string()}),
                };
                let _ = tx.send(event);
            }
        }
    });
    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        let event = rx.recv().await?;
        Some((Ok::<_, std::convert::Infallible>(format!("{event}\n")), rx))
    });
    Ok((
        [
            ("Content-Type", "application/x-ndjson"),
            ("Cache-Control", "no-store"),
            ("X-Accel-Buffering", "no"),
        ],
        Body::from_stream(stream),
    )
        .into_response())
}
