# Folio — A Full-Stack RAG Assistant Built with Rust

Folio is a full-stack retrieval-augmented generation (RAG) prototype. Upload a PDF or text file, ask a question, and open a citation to read the passage behind the answer.

I built Folio to learn Rust by implementing the retrieval pipeline directly. The Axum API and command-line client share the same code for extraction, embedding, vector search, and answer generation. The web interface uses React, TypeScript, Tailwind CSS, and locally adapted shadcn/ui components.

![Folio’s workspace with the document library, upload control and question composer](docs/images/workspace.png)

## From a question to a citation

<img align="right" width="230" src="docs/images/citation.png" alt="Folio on mobile showing a cited answer with its source passage expanded">

The [sample field notes](examples/field-notes.txt) record a river survey and assign follow-up work. Here’s one exchange from a live test.

**Who will calibrate the sensor and when?**

> Mira will calibrate the sensor before the next survey on 21 May.

Open the citation to see the filename, chunk number, and exact text. You can search across the library or narrow the search to one document.

The model selects numbered passages. Rust validates the numbers against the search results, removes duplicates, and supplies the original excerpts. If the answer has no citations, Folio reports that it found insufficient evidence.

<br clear="right">

## Architecture

```mermaid
flowchart TD
    UI[React web app] --> API[Axum REST API]
    API --> RAG[Rust pipeline]
    CLI[Command line] --> RAG
    RAG -->|PDF or TXT| Extract[Extract and chunk]
    Extract --> Embed[Qwen3 embeddings]
    RAG -->|Question| Embed
    Embed -->|Store or search vectors| DB[(Qdrant)]
    DB -->|Top five passages| Chat["GPT-OSS via NHR@FAU"]
    Chat -->|Answer and passage numbers| Check[Validate citations in Rust]
    Check --> Result[Answer with original excerpts]
```

- **Indexing** runs PDF parsing on Tokio’s blocking thread pool. The chunker prefers word boundaries and overlaps adjacent passages by 180 characters. The backend checks each embedding batch before writing to Qdrant.
- **Retrieval** uses cosine similarity and an optional document filter. The model sees up to five passages for each question.
- **Generation** uses the [NHR@FAU OpenAI-compatible gateway](https://hpc.fau.de/request-llm-api-key/) for chat and embeddings. The defaults are `gpt-oss-120b` and `Qwen3-Embedding-4B`. See [model configuration](docs/models.md) for aliases and vector dimensions.

## Run locally

You need Docker with Compose and an NHR@FAU key with access to both models. You can run the [tests](#tests) without an API key.

```sh
git clone https://github.com/abdullahalzubaer/rust-rag-assistant.git
cd rust-rag-assistant
```

1. From a fresh checkout, copy `.env.example` to `.env`. Keep your existing file if you already have one.
2. Set `nhr_fau_api` in the root `.env`. The backend is the only service that receives this key.
3. Build the images, check the available models, and start the app.

```sh
docker compose build
docker compose run --rm --no-deps backend models
docker compose up -d
```

Open [localhost:8080](http://localhost:8080) and upload [field-notes.txt](examples/field-notes.txt) to reproduce the example. Run `docker compose logs backend` for service errors and `docker compose down` to stop. The Docker volume preserves the library between runs.

## Repository guide

| Path | Contents |
| --- | --- |
| [backend/src](backend/src) | Rust pipeline, Axum routes, CLI and tests |
| [frontend/src](frontend/src) | React chat, document library, source viewer and API client |
| [frontend/tests](frontend/tests) | API client tests using the Node test runner |
| [examples](examples) | Synthetic document for a first query |
| [docs/development.md](docs/development.md) | CLI walkthrough, Rust concepts and HTTP examples |
| [docker-compose.yml](docker-compose.yml) | Local Nginx, Rust and Qdrant services |

## Tests

```sh
(cd backend && cargo test --locked)
(cd frontend && npm ci && npm test)
(cd frontend && npm run build)
docker compose config --quiet
```

Alternatively, run `docker compose build` to test and package both services without installing Rust or Node locally. The Rust tests cover Unicode overlap, input validation, model lookup, citation checks and an HTTP round trip against in-process FAU and Qdrant stand-ins. They need loopback sockets. The Node tests mock fetch and check multipart upload, scope selection, deletion and error responses. Neither suite needs a real key. The sample walkthrough above exercises the live services.

## Data and limits

- Keep this single-user learning app on localhost. Anyone with server access shares the same library and can add or remove documents. There is no authentication.
- FAU receives document text for embedding, questions for retrieval, and the question, matching text and filenames for generation. Use only material permitted under [FAU’s research and development terms](https://hpc.fau.de/request-llm-api-key/).
- Qdrant persists text and vectors. The original upload is processed in memory. Chats and cited excerpts stay in the current page until cleared or reloaded. Each question is independent. Only the theme choice is saved in browser storage.
- The upload limit is 10 MiB per file, 2,000,000 bytes of extracted text and 256 chunks. Scanned pages require OCR before upload. Questions are limited to 2,000 characters. Search uses the five closest passages, so broad summaries can miss sections of a long document.
