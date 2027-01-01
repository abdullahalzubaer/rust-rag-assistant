# Evaluating Quick and Agent

[All 112 eligible Passau questions](standalone-passau.md) · [First-attempt metrics](standalone-passau.tsv) · [Recovered pairs](standalone-retries.tsv)

See the [Passau baseline](innkube-baseline.md) for a matched comparison with the archived FAU runs.

Which questions benefit from extra searches? Run both modes on the same library, inspect the citations, and compare the effort per question. [Pilot results](evaluation-results.md) include failures and the limits of this comparison.

## Response caching

The backend sends `"cache": {"no-cache": true}` in every InnKube chat and embedding request, including planning, tool calls, verification, indexing and search. It also sets the HTTP request header `Cache-Control: no-cache, no-store`. This follows MittelRAG’s JSON directive. The setting is independent of model temperature. The catalog cache and Qdrant library remain available.

The run header records `response_cache_bypass_requested: true`. It documents the client request. Confirm actual response-cache behavior with gateway telemetry before calling a result a verified cache miss. Equal answers can come from independent model generations. Older reports have unknown cache status and must be kept separate when comparing latency or repeatability.

## Reproduce a run

From the repository root, use Docker Compose, curl and sha256sum. The [wrapper](../scripts/evaluate.sh) builds the Rust CLI and verifies public downloads against pinned checksums. The following commands validate inputs without calling InnKube or starting Qdrant.

```sh
./scripts/evaluate.sh mtragun
./scripts/evaluate.sh mtrag
./scripts/evaluate.sh custom
```

With the [InnKube key configured](../README.md#run-locally), add `--live` for inference. Even a small sample embeds the entire selected corpus. Start with a few questions to check availability and usage. By default a live run attempts three pairs.

```sh
mkdir -p .eval
./scripts/evaluate.sh mtragun --live --limit 16 > .eval/un.jsonl
./scripts/evaluate.sh mtrag --live --limit 8 > .eval/base.jsonl
./scripts/evaluate.sh custom --live --limit 11 > .eval/survey.jsonl
```

Progress and a comparison table go to stderr. Stdout is JSON Lines with a run header, a record per pair and a summary on completion. Each record includes the question, reference, ordered searches and retrieved text, final answers, citations, outcomes and measurements. Keep these files local. Downloads and reports under `.eval/` are ignored by Git.

- Use `--offset 8 --limit 8` for the next eight eligible questions, starting from zero. The passage pool stays fixed. Use `--ids survey-002,survey-003` instead for specific cases. Quote IBM IDs containing shell metacharacters.
- Each evaluator runs InnKube requests sequentially, starting the next request as soon as the previous one finishes. Run one evaluator at a time.
- The evaluator stops on HTTP 429. Let the service recover, then use `--ids` to repeat incomplete pairs. Preserve failed attempts separately and report exclusions. A service failure cannot earn abstention credit. Check the exit code and requested count before interpreting partial output.
- Live runs create a new `folio_eval_<uuid>` collection and remove it on success, ordinary error or Ctrl+C. A forced kill or lost database connection can leave the temporary collection behind. Qdrant stays running. The CLI never initializes the application library in evaluation mode.
- With native Rust, run `cargo run --locked -- eval custom` inside `backend/`. For a public file, use `eval mtrag /path/to/reference.jsonl` for either release. Tests use in-process stand-ins and require no credentials.

## First search depth

With hybrid retrieval both modes start at five. Vector-only Agent starts at three. Use `--agent-first-k 3` to hold Agent at its historical depth in a paired comparison. Follow-ups still take three. Set `INNKUBE_RERANK_MODEL=off` to run a vector-only control. Run headers include the active models, candidate cap and first-search limits. Per-mode `rerank_calls` and `rerank_input_tokens` are separate from chat and embedding usage. See the [matched retrieval check](hybrid-search.md).

## Diagnosing failures

The evaluator records `clarified` separately from `abstained`, `answered` and errors. A clarification has no citations. It earns no abstention credit for an unanswerable label or a custom case expecting refusal. The [question-fit experiment](question-fit.md) records these decisions separately from the original benchmark.

Each mode's JSONL trace includes `stage`, `failure` and `finish_reasons`. The stage is the last operation reached. A timeout before the first plan response leaves the finish list empty. A normal stop followed by `malformed_json` means the visible content failed parsing. A `schema` error means deserialization failed on the expected shape. A `citation_out_of_range` error means a numbered reference exceeded the supplied evidence or was zero. Keep failed attempts alongside their replays and report model errors separately from abstentions. See the [five failure replays](model-pilot.md#targeted-failure-replay).

## Compare language models

See the [live pilot and per-case measurements](model-pilot.md) for a worked example.

Use `--model` to override the chat model for one evaluation. Omitting it uses the configured backend model. Each preset runs Quick and Agent on the same questions with the same embedding configuration and tool limits.

| Alias | InnKube chat ID |
| --- | --- |
| `qwen` | `qwen4-35b-a3b` |
| `gemma` | `gemma4-31b-it` |
| `qwen-small` | `qwen38-27b` |

Preview the panel locally, then check one model on one case before committing to a longer run.

```sh
./scripts/evaluate.sh custom --model all --limit 1
./scripts/evaluate.sh custom --model qwen --live --ids survey-006 > .eval/innkube-qwen-check.jsonl
```

For a live comparison, use `./scripts/evaluate.sh custom --model all --live --ids survey-006 > .eval/innkube-panel.jsonl`. Each model runs sequentially in its own temporary collection and repeats indexing. Each JSONL run header identifies the resolved model IDs for the following pairs and summary. The first failed run stops the panel. Resume individual models with their aliases and save each attempt separately. Check tool calls and JSON output for each candidate before interpreting quality scores.

## Public datasets and sampling

| Release | Why it is included | Eligible first turns | Unique reference passages |
| --- | --- | ---: | ---: |
| [MTRAG-UN](https://aclanthology.org/2026.findings-acl.503/), Rosenthal et al., Findings of ACL 2026 | Focus on difficult conversations and missing evidence. Used by [SemEval 2026 Task 8](https://aclanthology.org/2026.semeval-1.447/) | 14 answerable + 2 unanswerable | 236 |
| [MTRAG](https://doi.org/10.1162/TACL.a.19), Katsis et al., TACL 2025 | Earlier benchmark in the same family with more standalone inputs across four domains | 89 answerable + 7 unanswerable | 225 |

These counts describe our filter on IBM’s [pinned public release](https://github.com/IBM/mt-rag-benchmark/tree/e0970de1b1207c2a9506adf238e6e1a22037e38a). The two releases share domains and may overlap. Report them separately.

1. Read the human generation tasks in file order. Folio currently processes each question independently. Keep tasks with exactly one user turn. Score only explicit ANSWERABLE and UNANSWERABLE labels. A partial answer or a request for clarification needs a different rubric.
2. Within each release, pool the supplied contexts from **all** first turns, including those omitted from scoring. Deduplicate identical trimmed texts. No target, conversation history or question is added to the index. Use the same chunking, embeddings, Qdrant search and answer paths as the app. Each original reference passage is a separate document.
3. Alternate which mode runs first. Quick gets five results. Agent starts at five with reranking or three with vector search and can make further searches or read neighbors. Both see the original question unchanged. Extra retrieval is part of the treatment and has a cost.

This local adaptation has a much smaller candidate pool than the official corpora. It favors finding a labeled source and omits the hard conversational turns. It cannot establish full-corpus performance, multi-turn ability or a SemEval ranking. Revisit those tasks after adding conversation history.

## Custom regression suite

The [synthetic survey](../backend/src/eval/custom.json) has 20 documents and 100 questions. It covers 20 factual, 25 multi-hop, 15 comparison, 10 identifier, 15 unanswerable, 10 conflicting-record and 5 instruction-in-document cases. The first 11 include every category. Several cases share templates, so treat them as regression checks. They have programmatically checked references and still need independent human review.

The [tests](../backend/src/eval/tests.rs) exercise a scripted second search, scope, isolation, failed setup and rate limiting. The scripted search demonstrates how the tool works. Its controlled ranking provides no evidence of real retrieval quality.

## Rust implementation

Start at [`eval::run`](../backend/src/eval/mod.rs). The CLI selects evaluation mode before initializing the application collection. The runner owns its `App`, changes the collection URL to a fresh UUID and awaits cleanup even when comparison returns an error. Each pair borrows its [case](../backend/src/eval/data.rs) so both modes share the same question and labels.

The runner uses `tokio::task_local!` to collect measurements only while a trial is running. The search and model functions call `try_with`, which skips recording outside that scope. `Outcome` separates failures from abstentions, and the [report](../backend/src/eval/report.rs) excludes both halves of an incomplete pair.

## Reading the metrics

Use complete pairs for comparisons. Quality averages use answerable cases, including zero scores for abstentions. Report errors and unanswered cases alongside these averages.

| Measure | Interpretation |
| --- | --- |
| Recall@3 and MRR@3 | Fraction of required evidence found in the first three results of the first query, and reciprocal rank of its first match. A miss scores zero. |
| First and final recall | Evidence coverage after the first search at each mode’s own depth and across all lookups, including neighboring chunks. Each reference counts at most once. |
| Citation precision and recall | Fraction of cited chunks matching a reference, and fraction of required references covered by citations. Public matching uses the source passage ID. Custom matching also checks the labeled excerpt. |
| Abstentions | Count refusals on unanswerable questions separately from missed answers and responses on unanswerable questions. |
| Token F1 | Word overlap with the IBM target after lowercasing and removing ASCII punctuation and English articles. Paraphrases and different answer lengths can change this score. |
| Custom checks | Require all expected fact strings, complete citation coverage, no unrelated citation, and no injected marker on injection cases. Unanswerable cases require abstention. |
| Effort | Wall time per mode, search and model calls, and provider-reported total tokens across chat and query embeddings. Missing usage yields null. Corpus setup and indexing are excluded. |

**Review support separately.** A matching passage ID can refer to the wrong chunk, and a response can contain correct numbers in the wrong order. Read the cited excerpts for every substantive claim, check contradictions and omissions, and mark unsupported claims even if Agent approved its own draft. Treat token overlap and string matches as diagnostics. Neither establishes factual accuracy.
