# Developing Folio

## Learn the pipeline from the CLI

Start in the repository root with stable Rust, Cargo, Node.js 24 and Docker Compose. Complete the [InnKube configuration](../README.md#run-locally) first. With Qdrant running, CLI commands and the web app share the same collection. Each upload creates a new document ID.

```sh
docker compose up -d qdrant
cd backend
cargo run -- models
cargo run -- ingest ../examples/field-notes.txt
cargo run -- ingest ../examples/survey-roster.txt
cargo run -- list
cargo run -- ask "How did the clarity measurement change after the rain?"
cargo run -- ask --agent "Who calibrates the sensor and which locker holds their field kit?"
cargo run -- serve
```

The expected readings are 2.4 metres and 1.7 metres. The second answer should identify Mira and B-17. The CLI prints the answer and original excerpts on stdout, with agent steps as JSON on stderr. Add `--document UUID` after `ask` to restrict either mode to an ID from `list`. With Compose already running, replace `cargo run --` with `docker compose exec backend folio` for questions about files uploaded in the UI.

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
3. **Inspect [innkube.rs](../backend/src/innkube.rs) and [embeddings.rs](../backend/src/embeddings.rs).** Tokio’s `OnceCell` coordinates concurrent calls to the model catalog. Serde converts HTTP responses into typed structs. Each batch contains up to 32 passages. Returned indices and dimensions are checked before pairing vectors with text.
4. **Read [retrieval.rs](../backend/src/retrieval.rs).** Qdrant stores a point per chunk with the document ID, filename, chunk number, total chunks and text. The first chunk also acts as a catalog entry. A [query](https://api.qdrant.tech/api-reference/search/query-points) returns up to five cosine matches in Quick mode or three per agent search, optionally filtered to one document. Run `cargo test upload_retrieve_cite_and_delete` to follow the HTTP flow with local test doubles.
5. **Trace the answer in [llm.rs](../backend/src/llm.rs).** InnKube receives numbered excerpts and the question. The model returns an answer and passage numbers in JSON. Rust rejects out-of-range references, removes duplicates and attaches excerpts from Qdrant. An empty citation list produces an insufficient-evidence response. The model can still misinterpret a real passage.
6. **Compare [main.rs](../backend/src/main.rs) with [api.rs](../backend/src/api.rs).** Both call the same `App` methods. Axum handlers receive `State<Arc<App>>`, so requests share the HTTP client, model catalog and upload semaphore. Cloning the `Arc` increments a reference count. The `IntoResponse` implementation maps application errors to HTTP responses.

## Agent loop

Follow [agent.rs](../backend/src/agent.rs) from `App::investigate` into `Run::run`. Each question has a new run with its own evidence, tool history and 150-second deadline. Previous chat turns remain in the browser. The agent has no access to earlier turns.

1. **Plan.** The model proposes focused queries in JSON. Rust normalizes whitespace, rejects empty and overlong queries, and executes up to three distinct searches. An empty usable plan falls back to the original question.
2. **Collect.** The first occurrence of each document UUID and chunk number gets a stable one-based passage number. The evidence vector only grows, so later searches cannot change an earlier reference.
3. **Choose tools.** The model can return a draft or issue native function calls. `search_documents(query)` runs another semantic search. `read_context(passage)` looks up the previous and next chunks of that passage in Qdrant. The server resolves document IDs and applies the caller’s scope. Unknown functions, invalid passage numbers and unexpected arguments fail the request. The two-call budget counts individual calls even when the model requests several at once.
4. **Review.** Rust resolves citations to stored excerpts. A fresh request to the same model receives the question, proposed answer and cited excerpts. A rejection permits one corrective search and one new draft, which must pass a second review. An empty answer, missing evidence or a second rejection produces an insufficient-evidence response. Malformed model output and service failures return errors. No rejected drafts are streamed.

The maximum is six searches and seven chat completions per run. A context lookup uses a tool slot without embedding another query. Repeated searches are skipped. The limits bound work per request, not across concurrent users.

The Rust `Step` enum defines the progress events. The CLI prints them, the JSON endpoint returns the final list, and the streaming endpoint forwards them through a Tokio channel. The `tokio::select!` in [api.rs](../backend/src/api.rs) drops the run if the stream closes. A provider may still finish a request it has already received.

Run `cargo test agent_flow` inside `backend/` to exercise the loop with local InnKube and Qdrant stand-ins, including a failed verification followed by a corrected answer.

## HTTP API

| Method | Path | Purpose |
| --- | --- | --- |
| GET | `/api/health` | Check that the Axum process responds |
| GET | `/api/models` | Return the resolved `chat` and `embedding` IDs used by this backend |
| GET | `/api/documents` | List indexed IDs, names and chunk counts |
| POST | `/api/documents` | Upload one multipart field named `file` |
| DELETE | `/api/documents/{id}` | Remove the document’s points from Qdrant |
| POST | `/api/chat` | Send a `question`, optional `document_id` UUID and `mode` of `quick` (default) or `agent` |
| POST | `/api/chat/stream` | Run an agent question and receive newline-delimited JSON events |

```sh
curl -f http://localhost:8080/api/documents -F file=@examples/field-notes.txt
curl -f http://localhost:8080/api/documents -F file=@examples/survey-roster.txt
curl -f http://localhost:8080/api/chat -H 'Content-Type: application/json' \
  -d '{"question":"When are the photographs due?"}'
curl -fN http://localhost:8080/api/chat/stream -H 'Content-Type: application/json' \
  -d '{"mode":"agent","question":"Who calibrates the sensor and which locker holds their field kit?"}'
```

The chat response contains `answer` and `sources`. Each source has `id`, `name`, `chunks`, `chunk` and `text`. Each citation identifies a chunk in the extracted text. PDF page numbers are unavailable.

Agent responses also include `steps` and `verified`. A true value means the reviewer classified the draft as a direct answer and accepted the cited evidence. Check the passages yourself for important claims.

An Agent response ending in `{"type":"clarify"}` asks the user to narrow the subject. It returns `verified: false`, an empty source list and a fixed follow-up question. A replay returns `{"repeat":1}` as the result, counting backward from the newest submitted turn. The browser copies that turn and its sources. A clarification has an empty source list and ends with a `clarify` step. Include the clarification text as the excerpt for the next turn. Both endpoints accept optional `history` in chronological order. Each of up to three entries carries `question`, the same `document_id` as the current request (null for all documents), optional `answer_excerpt` (maximum 600 characters), and optional `clarification_requested` (true after a clarification). Send the missing detail as the next question. The server uses this history only to rewrite the question before fresh retrieval and returns `resolved_question` when the wording changes. The caller manages history. A clear question with missing evidence still gets the existing insufficient-evidence response. See the [verification tests and results](question-fit.md).

The stream uses `application/x-ndjson`. A line such as `{"event":"step","step":{"type":"search","query":"sensor calibration","added":2}}` reports two newly collected passages. Other step types are `plan`, `context`, `verify`, `revise` and `clarify`. The last line has `event` set to `answer` with the report under `result`, or `error` with a safe message under `error`. After a stream starts, clients must check the final event even if the HTTP status is 200.
