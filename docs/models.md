# FAU model configuration

The `models` command queries the FAU catalog for your key without starting Qdrant. The defaults are `gpt-oss-120b` and `Qwen3-Embedding-4B`. Folio accepts case differences and publisher prefixes. If the gateway uses different IDs, set `FAU_CHAT_MODEL` and `FAU_EMBEDDING_MODEL` in `.env` to the corresponding IDs and rerun `docker compose up -d`. The catalog is cached after the first successful lookup in each backend process.

The embedding code uses [Qwen3-Embedding-4B’s 2,560 dimensions and query instruction format](https://huggingface.co/Qwen/Qwen3-Embedding-4B). Use the embedding override for an alias of this model. Switching embedding models requires checking the dimension and query format, choosing a new collection name in `main.rs`, and indexing the documents again. Mixing embeddings from different models makes search unreliable.

## Agent mode

The chat model must support OpenAI-compatible Chat Completions function calls, including messages with the `tool` role. It must also follow JSON instructions for planning, drafting and reviewing. The default `gpt-oss-120b` was tested against the FAU gateway. If a replacement model lacks tool calling, select Quick mode. Both modes use the same embeddings and collection, so switching between them requires no reindexing.
