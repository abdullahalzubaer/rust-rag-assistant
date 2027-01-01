# Folio RAG roadmap

Folio is a Rust learning project. Each stage adds a capability that can be tested against the previous one. Keep Quick and Agent available as baselines.

**Current stage** — Quick and Agent have a [paired evaluation pipeline](docs/evaluation.md) and [initial results](docs/evaluation-results.md). The web chat supports follow-ups in both modes, and everyone with access shares one library.

**Next step** — Compare section-aware chunking with the fixed-window baseline on research papers. Keep the current retrieval settings fixed.

## Development priorities · 2027-01-02

This order guides feature work. The numbered stages below group related tasks and retain the evaluation history.

| Priority | Feature | How to check it |
| --- | --- | --- |
| 1 | Structure-aware chunking | Keep headings, paragraphs and page ranges together where possible. Check whether retrieval finds each research question and its findings. |
| 2 | Inline citations | Link individual claims to supporting excerpts. Confirm each link opens the correct passage and PDF page when available. |
| 3 | Hierarchical RAG | Compare section summaries with passage search on whole-paper questions. Trace summary claims back to original passages. |
| 4 | Persistent conversations | Restore messages, document selection and citations after reload. Test deletion and prevent removed documents from entering follow-up context. |
| 5 | Index versioning | Detect incompatible settings, rebuild separately and verify rollback after a failed rebuild. |
| 6 | Authentication and access control | Verify that two users cannot access each other’s documents, chats or tool results. Complete before shared deployment. |
| 7 | Graph-enhanced RAG (optional) | If cross-document relationships are still missed, compare entity traversal with the strongest existing retrieval method. |

### First comparison

Use the two existing research papers in separate test indexes, leaving the active library untouched. Start with the [current chunker](backend/src/chunking.rs) using 1,500 characters and 180 characters of overlap. Change only the chunk boundaries and section metadata. Keep the embedding model, retrieval settings and passage budget fixed.

Before testing, mark the supporting passages for questions about goals, methods and findings. Compare evidence coverage, page accuracy and chunk count. Inspect missed passages and retain the fixed-window fallback for documents without reliable headings. Use this small comparison to decide whether a larger benchmark is warranted.

## Completed

### 1. Single-search RAG · Quick

- [x] Extract text from PDF and TXT files, split it into overlapping Unicode-safe passages and embed them in batches.
- [x] Store text, metadata and vectors in Qdrant. Search by cosine similarity across the library or within one document.
- [x] Generate an answer from up to five passages. Validate citation numbers, show original excerpts and withhold uncited answers.
- [x] Share the Rust pipeline between the CLI and Axum API. Add a responsive React chat, document management, Docker Compose and CI.

**Check it** — Upload [field notes](examples/field-notes.txt) and ask “How did water clarity change after the rain?” The cited passage should show a drop from 2.4 to 1.7 metres.

**Rust focus** — Follow borrowed text into owned chunks in [chunking.rs](backend/src/chunking.rs), then follow the async search in [retrieval.rs](backend/src/retrieval.rs).

### 2. Agentic RAG · Agent

- [x] Plan up to three searches, deduplicate results and give each passage a stable citation number.
- [x] Allow two read-only follow-up tool calls to search again or read adjacent chunks, respecting the selected document.
- [x] Review the draft against cited passages. Allow one revision with an optional search, then withhold unsupported answers.
- [x] Bound each run by time and call limits. Stream progress, support cancellation and show the final evidence.
- [x] Show the resolved model IDs below the question box in both modes. Keep diagrams independent of model versions.

**Check it** — Add the [roster](examples/survey-roster.txt). Ask “Who calibrates the sensor and which locker holds their field kit?” Look for Mira, B-17 and both sources. Restrict the same question to the field notes. The locker number should now be unavailable.

**Rust focus** — Trace the tool loop and progress enum in [agent.rs](backend/src/agent.rs), cancellation in [api.rs](backend/src/api.rs) and simulated provider failures in [tests.rs](backend/src/tests.rs).

## In progress

### 3. Establish an evaluation baseline

Each example file fits in one [1,500-character chunk](backend/src/chunking.rs). Quick retrieves up to five chunks and Agent retrieves up to three per search. Both can see the entire example library on the first search, even if the ranking is poor.

**3a. Make the walkthrough repeatable**

- [x] Define Rust test cases with a question, document scope, expected facts, supporting excerpts and expected outcome.
- [x] Automate the three checks in a [Rust CLI runner](backend/src/eval/mod.rs) with an isolated collection and a cleanup test for failed runs.
- [x] Add deterministic tests to the Docker build. Make live evaluation opt-in and record the code revision, dataset version, model IDs and settings through the [wrapper](scripts/evaluate.sh).

**3b. Test whether more searching helps**

- [x] Test a scripted follow-up search and run a live pilot with both modes searching freely.
- [x] Add [100 synthetic cases](backend/src/eval/custom.json) with multiple crews, multi-chunk evidence, exact codes, conflicting dates, missing facts and embedded instructions.
- [x] Record per-search evidence, citations, provider usage, time and failure outcomes in local evaluation reports.
- [x] Compare eligible first turns from MTRAG-UN (2026) and a sample from MTRAG (2025). Revisit multi-turn tasks in stage 6.
- [x] Add [five chat model presets](docs/evaluation.md#compare-language-models) for sequential Quick and Agent comparisons with fixed embeddings.
- [x] Run a compatibility check and [five-model comparison](docs/model-pilot.md) on five held-back questions. Track incomplete responses separately.
- [x] [Replay the five Agent errors](docs/model-pilot.md#targeted-failure-replay). Three planner calls timed out and one revision failed JSON parsing. One prior timeout recovered.
- [ ] Check DeepSeek planning latency and Granite JSON reliability before including them in a larger panel.
- [ ] Independently review reference labels and claim support. Reserve unseen questions before tuning and check whether results hold on larger candidate pools.

| What to compare | How to score it |
| --- | --- |
| Retrieval | Of answerable questions, how many had **all** required facts in the first search, then anywhere in the run? |
| Answer quality | How many answers contain all expected facts with supporting citations? Check the excerpts independently of the agent’s own verdict. |
| Missing evidence | Count correct abstentions, unsupported answers and refusals on answerable questions separately. Give timeouts and service errors their own category. |
| Effort | Compare elapsed time, searches, embedding calls and language model calls per question. Repeat close live comparisons to check variability. |

**Done when** — One command produces a side-by-side report with per-question failures and totals. Save the first live comparison in the progress log. A scripted success demonstrates the tool flow. Only live results can show whether that flow helps on this corpus.

**Rust focus** — Deserialize cases with Serde. Use an enum for answered, insufficient evidence and failed runs so a timeout can never count as a correct abstention.

### Choosing what to build after the baseline

| Observed problem | First change to test |
| --- | --- |
| Required text disappeared during extraction or was split across chunks | Check extraction and chunk boundaries in stage 4 |
| Text exists but searches miss names or exact codes | Try keyword search with vector search in stage 5 |
| Relevant passages appear in the candidate list but fall outside the final selection | Try reranking in stage 5 |
| The model saw the necessary facts but omitted one or cited the wrong source | Replay the saved passages with a revised answer or verification prompt before changing search |
| Agent and Quick give equally supported answers but Agent costs more | Test routing in stage 6 |

Change one thing at a time. Pick the target metric and acceptable latency or call budget before comparing results. Check held-out questions and reject any change that exposes out-of-scope evidence. Record regressions as well as improvements.

## Implementation and remaining work

### 4. Improve indexing and source navigation

- [ ] Record the embedding model, dimensions, query format and chunking settings with the index. Check compatibility before reading or writing vectors, including when two models have the same dimensions.
- [ ] Rebuild into a separate collection from supplied source files. The server discards original uploads and the uploading browser keeps PDF copies locally, so ask for re-upload when needed. Test a failed rebuild and rollback before switching the active collection.
- [x] Record physical PDF page ranges and link citations to the original PDF in the uploading browser.
- [ ] Preserve section hierarchy and paragraph boundaries. Compare evidence coverage with fixed-size chunks.
- [ ] Add inline citations that connect individual claims to verified source excerpts and retain page navigation.

**Done when** — A citation leads to the correct extracted text in test documents, an incompatible configuration cannot mix vectors, and a failed rebuild leaves the previous index usable. Compare evidence coverage with stage 3.

### 5. Add hybrid retrieval and reranking

- [x] Combine filtered vector and keyword candidates, deduplicate and rerank. See the [hybrid evaluation](docs/hybrid-search.md).
- [ ] Compare reciprocal rank fusion with the current candidate merge.
- [x] Compare hybrid retrieval and reranking with vector search on matched questions.
- [ ] Isolate the contributions of candidate pool size and reranking.

**Done when** — Compare retrieval variants with the same questions and passage budget within each mode. Report evidence coverage, supported answers and latency against stage 3. Check that deleting a document removes it from both search paths.

### 6. Support conversational and adaptive retrieval

- [x] Add clarification, answer replay and opt-in [Auto routing](docs/auto-routing.md). Keep manual mode selection.

- [x] Use a bounded history to turn follow-ups into standalone questions. Retrieve fresh evidence for each answer. Reset context on a new chat, scope change or removal of a referenced document.
- [ ] Persist conversations across reloads and support deletion. Restore document scope and exclude deleted sources from future context.
- [ ] Extend the [eight-question Auto pilot](docs/auto-routing.md) with held-out standalone questions, multi-part questions and multilingual follow-ups before changing defaults. Compare support and cost against Quick and Agent.

**Done when** — “Who calibrates the sensor?” followed by “Where is her kit?” finds the roster. Switching to the field notes alone prevents reuse of the locker answer. Adopt routing only if it reduces effort while preserving answer quality on held-out questions.

### 7. Make shared deployment safe and operable

This work can start alongside evaluation. Complete it before moving beyond localhost, even if the retrieval experiments are unfinished.

- [ ] Add authentication, user-owned libraries and authorization on every document, search and tool operation before exposing the app beyond localhost.
- [ ] Add request and concurrency limits, redacted metrics and tests for misleading instructions inside retrieved text.
- [ ] Exercise backups, restores, provider outages, cancellation and concurrent uploads under load.

**Done when** — Integration tests with two accounts reject cross-account reads, searches, tool calls and deletes. A restore drill recovers a test library, and load tests document latency, resource limits and failure behavior.

### 8. Explore advanced retrieval and local inference · Optional

- [ ] Compare local embeddings and local language model inference through Rust provider interfaces. Check tool support and rebuild the index for each embedding model.
- [ ] Compare hierarchical retrieval with passage search for long-document summaries.
- [ ] If evaluation reveals missed relationships, test graph traversal over linked entities.

**Done when** — Each experiment has a reproducible comparison against the strongest earlier baseline, including citation quality, runtime and memory use. Record which ideas were adopted or dropped and why.

## Progress log

Check off tasks as they land. Add a row for each completed milestone or experiment with a commit, test or report link. Keep failed experiments here so the next iteration can build on them.

| Milestone | Evidence | Outcome |
| --- | --- | --- |
| Single-search RAG | [Initial implementation](https://github.com/abdullahalzubaer/rust-rag-assistant/commit/ff1d1ace00bf9a7f655117b8731b2ee3b8fe0320) | Working CLI, HTTP and web flows with cited answers |
| Agentic RAG | [Agent implementation](https://github.com/abdullahalzubaer/rust-rag-assistant/commit/45359491fe4dcf7c15500c597b164d53bf91a882) | Bounded tool calls, live progress and citation review |
| Model visibility | [Model lookup](backend/src/innkube.rs) · [API tests](backend/src/tests.rs) | Both modes display the same IDs used for inference |
| Evaluation pilot | [Protocol](docs/evaluation.md) · [Results](docs/evaluation-results.md) | Compare retrieval, citations, abstentions, latency and tokens on paired questions |
| Passau first-turn baseline | [Paired results and review](docs/standalone-passau.md) | 112 cases attempted, 109 valid pairs initially and 111 after one retry per failed case |
| Multi-model evaluation | [Synthetic pilot and replays](docs/model-pilot.md) · [Public results](docs/public-models.md) | Separate output validation failures from retrieval quality and review missing-evidence labels |
| PDF navigation | [Page extraction](backend/src/documents.rs) · [Local originals](frontend/src/pdfStore.ts) | Newly indexed PDFs retain physical page ranges |
| Agent recovery | [Agent](backend/src/agent.rs) · [Tests](backend/src/tests.rs) | One extra generation per run for recoverable model output errors, with citation checks retained |
| Hybrid retrieval | [Matched comparison](docs/hybrid-search.md) | Combined keyword and vector candidates with reranking. The individual contributions still need testing. |
| Conversational RAG | [Dialogue results](docs/dialogue-results.md) · [Clarification review](docs/clarification-review.md) | Added bounded history, clarification and answer replay within a chat |
| Auto routing | [Pilot and browser checks](docs/auto-routing.md) | Added opt-in routing while retaining manual Quick and Agent selection |
