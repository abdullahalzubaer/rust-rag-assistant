# University of Passau · InnKube

The backend uses the [FAITH LLM API](https://faith.pages.fim.uni-passau.de/public-docs/llm-api/). Set `innkube_api` in the root `.env`. The backend sends this key only to the fixed InnKube host. The UI displays the resolved IDs returned by `GET /api/models`. The provider dialog explains what leaves the server.

| Role | Deployment | Used for |
| --- | --- | --- |
| Chat | `qwen4-35b-a3b` | Quick answers, Agent planning, tool calls, drafts and verification |
| Embeddings | `octen-embedding-8b` | Document indexing, questions and follow-up searches |

Run `docker compose run --rm --no-deps backend models` to check the catalog. InnKube updates its model list quarterly. Set `INNKUBE_CHAT_MODEL` to an available chat ID and run `docker compose up -d backend` to override Qwen4. The catalog is cached per process. Chat changes reuse the existing index. Check function calling and JSON responses before comparing a new chat model in Agent mode. The [evaluation presets](evaluation.md#compare-language-models) override chat for one run.

## Document library

[Octen Embedding 8B](https://huggingface.co/Octen/Octen-Embedding-8B) returned 4,096 values per text in our live probe. Both search modes use cosine similarity in `folio_innkube_octen8b_v1`. The previous FAU library remains in `folio_qwen4b_v1` with 2,560 dimensions. Re-upload original files to index them on Passau. The app keeps indexed passages and discards original uploads. Migration leaves the earlier collection in place so you can choose which documents to send to Passau.

## Hybrid retrieval

Both modes search Qdrant using a vector and a separate keyword filter. The backend reserves 20 positions for semantic hits, then admits exact token matches (with extra weight for alphanumeric labels), removes duplicate document/chunk pairs and fills any remaining positions with vector hits. Both branches use the selected document ID. Text matching uses the existing payload and may scan unindexed text. This requires no re-upload of existing Passau documents.

The [Passau reranking endpoint](https://faith.pages.fim.uni-passau.de/public-docs/llm-api/#reranking-models) receives the question and up to 30 unique text chunks, one request per search with at least two candidates. The UI shows the resolved reranker in Models and provider. Quick and Agent take five passages initially. For Agent’s first planned query the reranker uses the original user question. Later searches rank against the individual follow-up and return three passages. Reading adjacent chunks incurs no reranking call. Citations always use the local source records.

Set `INNKUBE_RERANK_MODEL=off` and recreate the backend to compare the original vector-only retriever. The provider bypass request covers reranking. A failed reranking request returns a service error, which keeps partial evaluations visible. For a refusal with search hits, the UI presents at most three retrieved passages for inspection under **Unverified**. They never count as cited sources.

## Keeping the FAU baseline

The [earlier pilot](evaluation-results.md), [five-model comparison](model-pilot.md) and [public comparison](public-models.md) retain their original scores. Report new InnKube measurements separately. Each new run records the provider, resolved chat and embedding IDs and vector size. Changing both models can affect retrieval and answer quality. Use the same questions and corpus for a new baseline, then change only chat models for a controlled comparison.

Raw JSONL runs may contain documents. Keep them under the ignored `.eval/` directory and choose a new output filename for each live run. This workspace has a verified local copy of the FAU runs, reports and Rust sources under `.eval/baselines/fau/`. From that directory, run `sha256sum -c SHA256SUMS` to verify the copy. A fresh clone includes the published reports and measurements. Back up the private archive separately before deleting local evaluation data.
