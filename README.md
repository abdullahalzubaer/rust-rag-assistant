# Folio — Agentic RAG in Rust

Folio answers questions about PDFs and text files. It can plan several searches, follow a reference into a neighboring passage, and check its answer against the cited text. Open any source to read the original excerpt.

I built Folio to learn Rust by implementing the retrieval and tool-calling loop directly. The Axum API and command-line client share the same pipeline. The web interface uses React, TypeScript, Tailwind CSS, and locally adapted shadcn/ui components.

### Release v0.2.0

Choose Quick for a single search, Agent for multi-step research, or Auto to route the question. Follow-ups use recent conversation history. Hybrid search combines semantic and keyword matches before reranking. Agent can ask for clarification and has a single recovery attempt for invalid model output. Expand a PDF citation to open the cited page in the uploading browser.

Read the [technical report](docs/folio-report.pdf) for the architecture and experiments. See the [hybrid retrieval comparison](docs/hybrid-search.md) and [routing results](docs/auto-routing.md) for the measured trade-offs.

The [development roadmap](ROADMAP.md) tracks completed work and the next experiments. See [evaluation results](docs/evaluation-results.md) for a comparison of Quick and Agent.

![Folio showing the searches, citation check and two sources for an answer](docs/images/folio-v02-agent.png)

*The desktop and mobile screenshots use a scripted example with the two survey files below.*

## Try a question that needs two documents

<img align="right" width="220" src="docs/images/folio-v02-mobile-source.png" alt="The survey roster citation expanded on mobile">

Upload [field-notes.txt](examples/field-notes.txt) and [survey-roster.txt](examples/survey-roster.txt). Select **All documents** and **Agent**, then ask

**Who calibrates the sensor and which locker holds their field kit?**

The field notes assign the work to Mira. The roster puts her kit in locker B-17. Check that the answer cites both.

Now select only the field notes and ask which locker holds the calibrator’s kit. The agent can search again for Mira, but the selected document gives no locker number. Folio should report insufficient evidence. The exact queries and wording vary by run.

<br clear="right">

## Choose a mode

| | Agent | Quick |
| --- | --- | --- |
| Retrieval | Up to three planned searches, two follow-up tool calls and one corrective search | One search |
| Evidence | Hybrid search returns up to five passages initially and three on later searches. Vector-only mode starts at three. | Up to five passages |
| Checks | Rust validates references and a separate model call checks the cited evidence | Rust validates references |
| Entry points | Default in the UI, `ask --agent` in the CLI, `"mode":"agent"` in the API | UI toggle, default CLI and JSON API behavior |

Folio now combines vector search and keyword matches before [reranking the candidates](docs/models.md#hybrid-retrieval). If Folio withholds an answer, you can inspect the unverified search results separately from cited sources.

**Auto** resolves the follow-up first, then uses a local rule to pick Agent for comparisons and specific multi-part requests. Other questions use Quick. The response shows which mode ran. Manual Quick and Agent remain available. Send `"mode":"auto"` to POST /api/chat to receive `selected_mode` on searches. Auto uses the regular JSON endpoint.

Agent mode shows progress and supports cancellation. It makes more model calls and can take longer. A successful check means the model found support in the cited passages. It can still miss a contradiction or accept a mistake.

Both modes show the active language and embedding models below the question box. Select the model names to see their roles and what data goes to the provider.

## Architecture

```mermaid
flowchart TD
    Web[React] --> API[Axum]
    CLI[CLI] --> R[Rust pipeline]
    API --> R
    R -->|PDF or TXT| Index[Extract and chunk]
    Index --> Embed[Embedding model]
    Embed -->|Store vectors and text| Q[(Qdrant)]
    R -->|Agent| Plan[Language model plans searches]
    Plan --> Query[Embedding model encodes queries]
    Query -->|Search selected documents| Q
    Q -->|Vector and keyword candidates| Rank[Rerank up to 30 passages]
    Rank --> Decide{Need more evidence?}
    Decide -->|New search| Query
    Decide -->|Read adjacent chunks| Context[Load neighbors in the same file]
    Context --> Decide
    Decide -->|Ready or tool limit reached| Draft[Language model drafts answer]
    Draft --> Validate[Rust validates citations]
    Draft -->|Needs a specific subject| Clarify[Ask for clarification]
    Validate -->|No citations| Abstain[Insufficient evidence]
    Validate -->|Cited passages| Check{Does the draft answer the question with cited evidence?}
    Check -->|Ambiguous| Clarify
    Check -->|Yes| Answer[Answer and excerpts]
    Check -->|Off topic or unsupported| Query
    Check -->|Retry exhausted| Abstain
```

<details>
<summary>Plain-text version of the agent loop</summary>

```text
PDF or TXT -> Extract and chunk -> Embedding model -> Qdrant

Question -> Language model plans searches
                       |
                       v
           Embedding model encodes queries
                       |
                       v
           Search the selected documents in Qdrant
                       |
                       v
           Language model reviews the evidence
              |-- Follow up -> Search again or read nearby chunks
              '-- Ready or out of tool calls -> Draft an answer
                       |
                       v
           Rust checks the citation numbers
                       |
                       v
           Language model checks question fit and cited evidence
              |-- Ambiguous subject -> Ask the user to specify it
              |-- Direct and supported -> Answer with sources
              |-- Off topic or unsupported -> Revise once, with an optional search
              '-- Still unsupported -> Report insufficient evidence
```

</details>

- **Indexing** runs PDF parsing on Tokio’s blocking thread pool. The chunker prefers word boundaries and overlaps adjacent passages by 180 characters.
- **Retrieval** uses cosine similarity and an optional document filter. The read-only tools cannot alter the selection, upload files or delete data. See [the agent loop](docs/development.md#agent-loop) for the limits and failure cases.
- **Model access** uses the [Passau InnKube OpenAI-compatible gateway](https://faith.pages.fim.uni-passau.de/public-docs/llm-api/) for chat and embeddings. See [model configuration](docs/models.md) for current defaults, aliases and vector dimensions.

## Run locally

You need Docker with Compose and a Passau InnKube key with access to both models. You can run the [tests](#tests) without an API key.

```sh
git clone https://github.com/abdullahalzubaer/rust-rag-assistant.git
cd rust-rag-assistant
```

1. From a fresh checkout, copy `.env.example` to `.env`. Keep your existing file if you already have one.
2. Set `innkube_api` in the root `.env`. The backend is the only service that receives this key.
   The defaults are Qwen4 for chat and Octen for embeddings. If you have an earlier FAU library, re-upload the documents you want to use on Passau. [Index and results migration](docs/models.md#document-library)
3. Build the images, check the available models, and start the app.

```sh
docker compose build
docker compose run --rm --no-deps backend models
docker compose up -d
```

Open [localhost:8080](http://localhost:8080) and try the [two-document example](#try-a-question-that-needs-two-documents). Run `docker compose logs backend` for service errors and `docker compose down` to stop. The Docker volume preserves the library between runs.

## Repository guide

| Path | Contents |
| --- | --- |
| [backend/src](backend/src) | Rust pipeline, Axum routes, CLI and tests |
| [frontend/src](frontend/src) | React chat, document library, source viewer and API client |
| [frontend/tests](frontend/tests) | API client tests using the Node test runner |
| [examples](examples) | Two synthetic documents for a cross-document query |
| [docs/development.md](docs/development.md) | CLI walkthrough, Rust concepts and HTTP examples |
| [docker-compose.yml](docker-compose.yml) | Local Nginx, Rust and Qdrant services |

## Evaluate retrieval and answers

The [Rust evaluator](docs/evaluation.md) compares Quick and Agent on first-turn questions from IBM’s MTRAG-UN (2026) and MTRAG (2025), plus 100 synthetic regression cases. Each run uses its own temporary Qdrant collection. Live runs use the configured InnKube account.

```sh
./scripts/evaluate.sh mtragun
./scripts/evaluate.sh mtragun --live --limit 3 > .eval/pilot.jsonl
```

## Tests

```sh
(cd backend && cargo test --locked)
(cd frontend && npm ci && npm test)
(cd frontend && npm run build)
docker compose config --quiet
```

Alternatively, run `docker compose build` to test and package both services without installing Rust or Node locally. The Rust tests cover Unicode overlap, input validation, model lookup, citation checks and an HTTP round trip against in-process InnKube and Qdrant stand-ins. They need loopback sockets. The Node tests mock fetch and check multipart upload, scope selection, deletion and error responses. Agent tests also cover the tool budget, document scope, revision, abstention, streaming errors and cancellation. Neither suite needs a real key. The sample walkthrough above exercises the live services.

## Data and limits

- Keep this single-user learning app on localhost. Anyone with server access shares the same library and can add or remove documents. There is no authentication.
- InnKube receives document text for embedding, questions, generated queries, matching text and filenames. Agent mode also sends drafts and their cited passages for review. Use only material permitted under [InnKube’s research and development terms](https://faith.pages.fim.uni-passau.de/public-docs/llm-api/).
- Qdrant persists text and vectors. The original upload is processed in memory. Chats and cited excerpts stay in the current page until cleared or reloaded. Quick and Agent send up to three prior questions and up to 600 characters from each cited answer or clarification to the chat provider to resolve follow-ups. This adds one model call when history exists. Both modes search again for evidence when answering a new question or changing the explanation. If a reference is ambiguous, Folio can ask which subject you mean. It can also replay one of the last three responses with its original citations when it recognizes a paraphrased repeat request. In Agent, reply directly to a clarification with the missing detail. “Say it again?” replays the previous response and sources locally. Start a new chat or change the document selection to reset context. Reopening a chat restores its selection. Changing the library resets context for all-document chats and chats about a removed file. The browser stores the theme and keeps uploaded PDFs in IndexedDB for page links. Removing a PDF in that browser deletes its copy. Clear site data to remove local copies if another client deleted the document.
- **PDF citations** show physical pages counted from 1, including blank pages. Expand a source to open the first or last cited page in the uploading browser’s PDF viewer. Other browsers still show the page range and excerpt. TXT files and older uploads retain chunk numbers. Re-upload older PDFs to index page locations.
- The upload limit is 10 MiB per file, 2,000,000 bytes of extracted text and 256 chunks. Scanned pages require OCR before upload. Questions are limited to 2,000 characters. Both modes use a limited set of passages, so broad summaries can miss sections of a long document.
