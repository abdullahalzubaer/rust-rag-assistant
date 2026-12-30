use crate::{
    App, AppError, Result,
    documents::{Document, MAX_BYTES},
    llm::Answer,
};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Multipart, Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use serde::Deserialize;
use serde_json::json;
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
}

async fn ask(State(app): Shared, Json(input): Json<Question>) -> Result<Json<Answer>> {
    Ok(Json(app.ask(input.question, input.document_id).await?))
}
