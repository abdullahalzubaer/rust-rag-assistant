# First-turn comparison across four domains

**Response cache status unknown.** These runs predate the [cache bypass request](evaluation.md#response-caching). Timing and repeatability may reflect provider caching.

**Historical FAU results.** For the active provider and index, see [Passau configuration](models.md).

**Quick retrieved more of the labeled evidence on average for all three models.** Agent cited a larger share of the references with GPT-OSS and Gemma, while Qwen cited a smaller share. GPT-OSS Agent achieved the highest mean citation recall. Quick used 12 calls per model and Agent used 34–35. All 18 comparisons completed after one cooldown.

| Model | Mode | Retrieval recall | Citation recall | Token F1 | Answerable questions answered | Labeled abstentions matched | Mean time | Calls |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| GPT-OSS | Quick | 95.8% | 70.8% | 0.261 | 4/4 | 1/2 | 2.14 s | 12 |
| GPT-OSS | Agent | 91.7% | 79.2% | 0.317 | 4/4 | 1/2 | 6.19 s | 34 |
| Qwen | Quick | 95.8% | 75.0% | 0.293 | 4/4 | 1/2 | 19.80 s | 12 |
| Qwen | Agent | 91.7% | 54.2% | 0.311 | 4/4 | 1/2 | 28.38 s | 34 |
| Gemma | Quick | 95.8% | 31.3% | 0.156 | 2/4 | 1/2 | 1.28 s | 12 |
| Gemma | Agent | 91.7% | 39.6% | 0.282 | 3/4 | 1/2 | 3.58 s | 35 |

Recall and token overlap are per-question means on four answerable questions. Times and chat plus query embedding calls include all six questions. Calls exclude setup and interrupted attempts. The sample supports keeping GPT-OSS as a baseline for further testing. Four answerable questions give too little information for a general accuracy ranking.

## Why the abstention labels need review

The mortgage question has zero labeled contexts, yet the pooled collection returned a passage about Canadian lending rules that directly discusses rolling debt into a home purchase. Both GPT-OSS modes cited that passage. The scorer counts this as an answer on a question labeled unanswerable. The passage is historical and jurisdiction-specific, so assess the scope of each answer separately.

## Interpreting the individual cases

On the conversation lookup, Gemma retrieved all labeled passages in both modes and abstained twice. The shortfall here occurred after retrieval. On the same question Qwen cited both references in Quick and one in Agent. On the astronomy question GPT-OSS Agent cited all four references and Quick cited two. Citing additional passages is useful only when their content contributes support.

FAU returned HTTP 429 on the first query embedding for Qwen's mortgage question. We stopped, retained both completed pairs and reran only the interrupted case after a cooldown. That single-case run put Quick first. We excluded the interrupted attempt from scores. Calls were sequential and we paused between batches. Corpus indexing ran again for each fresh collection. Timing covers individual trials, so load, caching and model order can affect it.

## Questions and setup

We compared GPT-OSS, Qwen and Gemma in Quick and Agent on six public questions. We selected the questions by release, domain and answerability before inference. All three models used the same reference pools, embeddings, retrieval budgets and follow-up instructions. Each question ran independently.

| Release | Zero-based positions after filtering | Question topics |
| --- | --- | --- |
| MTRAG | 12, 24, 49 | Astronomy, finding a conversation, mortgage debt |
| MTRAG-UN | 1, 7, 10 | International money transfer, comparison of two therapies, VA app platforms |

Positions 49 and 10 have no labeled answer. The other four have reference answers. The MTRAG questions were outside our earlier eight-question sample. The MTRAG-UN questions appeared in the earlier pilot, which used all eligible first turns. All models saw the same 225 or 236 passages for their respective release.

Use the [per-question results](public-models.tsv) for task IDs. To reproduce a run, pass one release's three distinct IDs as a single quoted comma-separated list to [the evaluation wrapper](evaluation.md#compare-language-models) with the release, model alias and `--live`. Each release uses a separate temporary index. File order determines which mode runs first, alternating within a release.

Reference recall measures the fraction of labeled passages retrieved. Citation recall measures the fraction cited. Token F1 measures answer wording against one target. We count an abstention when the system withholds an answer. Missing evidence labels describe the supplied benchmark task. A pooled collection can contain other relevant passages. These selected cases cannot establish a full-corpus ranking.
