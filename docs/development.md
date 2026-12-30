# Developing Folio

## Learn the pipeline from the CLI

Start in the repository root with stable Rust, Cargo, Node.js 24 and Docker Compose. Complete the [FAU configuration](../README.md#run-locally) first. With Qdrant running, CLI commands and the web app share the same collection. Each upload creates a new document ID.

```sh
docker compose up -d qdrant
cd backend
cargo run -- models
cargo run -- ingest ../examples/field-notes.txt
cargo run -- list
cargo run -- ask "How did the clarity measurement change after the rain?"
cargo run -- serve
```

The expected readings are 2.4 metres and 1.7 metres. The CLI prints each cited filename, one-based chunk number and original text after the answer.

For live frontend development, start a second terminal at the project root.

```sh
cd frontend
npm ci
npm run dev
```

Vite proxies `/api` to Axum at `127.0.0.1:3000`. The Docker build serves the React bundle through Nginx with the same API paths. The UI uses Tailwind CSS and local adaptations of the shadcn/ui button and textarea.

## Read the Rust code in stages

1. **Start with [chunking.rs](../backend/src/chunking.rs).** Run `cargo test chunking` in `backend/`. The function borrows a string using `&str` and returns owned `String` values. Rust strings use UTF-8. Indexing raw bytes at an arbitrary offset can split a character. This example collects characters, cuts near whitespace at up to 1,500 characters, and repeats 180 characters for context.
2. **Follow an upload through [documents.rs](../backend/src/documents.rs).** The `move` closure transfers the file bytes to Tokio’s blocking thread pool. The two question marks in `.await.map_err(…)??` handle separate failure paths. The task can fail to join, and the parser can reject the document.
3. **Inspect [fau.rs](../backend/src/fau.rs) and [embeddings.rs](../backend/src/embeddings.rs).** Tokio’s `OnceCell` coordinates concurrent calls to the model catalog. Serde converts HTTP responses into typed structs. Each batch contains up to 32 passages. Returned indices and dimensions are checked before pairing vectors with text.
4. **Read [retrieval.rs](../backend/src/retrieval.rs).** Qdrant stores a point per chunk with the document ID, filename, chunk number, total chunks and text. The first chunk also acts as a catalog entry. A [query](https://api.qdrant.tech/api-reference/search/query-points) returns up to five cosine matches, optionally filtered to one document. Run `cargo test upload_retrieve_cite_and_delete` to follow the HTTP flow with local test doubles.
5. **Trace the answer in [llm.rs](../backend/src/llm.rs).** FAU receives numbered excerpts and the question. The model returns an answer and passage numbers in JSON. Rust rejects out-of-range references, removes duplicates and attaches excerpts from Qdrant. An empty citation list produces an insufficient-evidence response. The model can still misinterpret a real passage.
6. **Compare [main.rs](../backend/src/main.rs) with [api.rs](../backend/src/api.rs).** Both call the same `App` methods. Axum handlers receive `State<Arc<App>>`, so requests share the HTTP client, model catalog and upload semaphore. Cloning the `Arc` increments a reference count. The `IntoResponse` implementation maps application errors to HTTP responses.

## HTTP API

| Method | Path | Purpose |
| --- | --- | --- |
| GET | `/api/health` | Check that the Axum process responds |
| GET | `/api/documents` | List indexed IDs, names and chunk counts |
| POST | `/api/documents` | Upload one multipart field named `file` |
| DELETE | `/api/documents/{id}` | Remove the document’s points from Qdrant |
| POST | `/api/chat` | Send a `question` and optional `document_id` UUID |

```sh
curl -f http://localhost:8080/api/documents -F file=@examples/field-notes.txt
curl -f http://localhost:8080/api/chat -H 'Content-Type: application/json' \
  -d '{"question":"When are the photographs due?"}'
```

The chat response contains `answer` and `sources`. Each source has `id`, `name`, `chunks`, `chunk` and `text`. Each citation identifies a chunk in the extracted text. PDF page numbers are unavailable.
