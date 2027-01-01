# Hybrid retrieval and reranking

## All 112 standalone questions

Hybrid retrieval found more labeled evidence for Agent. **Agent’s final retrieval recall increased from 93.4% to 97.7% and citation recall from 75.5% to 81.9%.** Quick retained the highest citation recall. [Matched per-question results](hybrid-pairs.tsv) · [Earlier vector baseline](standalone-passau.md)

The hybrid run completed 110 pairs on the first attempt. Two Agent responses failed JSON parsing. Both pairs completed on a single retry each. All 96 MTRAG and 16 MTRAG-UN questions are accounted for. The vector baseline had one unresolved case, leaving **111 matched pairs**. We used the first complete pair from each configuration. The TSV includes the extra hybrid pair for audit and contains no question or passage text.

| Mode and retrieval | Final recall | Citation recall | Reference token F1 | Mean time | Calls |
| --- | ---: | ---: | ---: | ---: | ---: |
| Quick · vector | 96.0% | 83.3% | 0.452 | 1.17 s | 222 |
| Quick · hybrid | 98.5% | 85.2% | 0.456 | 1.37 s | 333 |
| Agent · vector | 93.2% | 75.5% | 0.415 | 3.75 s | 767 |
| Agent · hybrid | 97.7% | 81.9% | 0.439 | 3.70 s | 1,022 |

Recall and token overlap are question-level means on 102 answerable pairs. Across those questions, Agent retrieved more reference evidence in 17 cases, tied in 81 and lost evidence in four. It improved citation recall on 21 and reduced it on 16. Quick improved citation recall on 12 and reduced it on 17. Magnitude matters here. Both modes abstained on eight of nine labeled unanswerable questions under both configurations.

Matched time and calls cover all 111 pairs per mode and exclude indexing and failed attempts. Quick used 111 reranking calls with 1,025,308 reported input tokens. Agent used 340 with 3,154,737. The observed response time depends on provider load and caching. The earlier baseline predated explicit cache bypass, and both answer verification and retrieval changed. The results describe the two deployed pipelines. They cannot isolate the effect of reranking on answer quality.

For comparison we fixed Quick at five and Agent at three results per search. Six hybrid pairs came from the pilot below and the remaining 106 ran in sequential batches. The app’s hybrid Agent default of five initial passages was not used here. Both runs use the same pinned first-turn pools and Passau chat and embedding models. [Evaluation settings](evaluation.md#first-search-depth)

The [retrieval configuration](models.md#hybrid-retrieval) combines semantic hits and token matches inside the selected scope. Qdrant returns up to 30 candidates per branch. Rust admits up to 30 distinct document and chunk pairs, then asks the reranker for the best evidence. A valid ranking must contain enough distinct, in-range positions with finite scores. Rust resolves those positions against the original passages. The reranker cannot manufacture a new source.

## Document regression

In the original 42-chunk report, a broad question about research takeaways ranked the conclusion ninth. Naming the conclusion and three research identifiers ranked it 21st. The old Quick budget was five. The diagnostic rerank of the dense top 30 moved the conclusion to fourth and first respectively. The definitions moved to first and second. This isolates reranking from the keyword branch.

After enabling hybrid search we checked both modes on both formulations. All four trials returned cited answers covering three research questions. The deployed HTTP checks also returned a sourced Quick answer and a verified streaming Agent answer. The agent's later searches prioritize their specific lead. The first search reranks against the user's full question even when the planner has split it into smaller tasks.

## Public pilot at a matched passage budget

We repeated the six public [standalone baseline](innkube-baseline.md) cases. Quick took five results, Agent took three per search using `--agent-first-k 3`. The app uses five initially in hybrid Agent mode, so this table keeps the old first-search limit to isolate the retrieval change. For each of the two pooled libraries we checked the question IDs, reference facts and evidence against the previous Passau run.

| Mode | Retrieval | First recall | Final recall | Citation recall | Provider calls | Reranker calls |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Quick | Vector | 95.8% | 95.8% | 79.2% | 12 | 0 |
| Quick | Hybrid and reranked | 95.8% | 95.8% | 87.5% | 18 | 6 |
| Agent | Vector | 68.8% | 79.2% | 75.0% | 44 | 0 |
| Agent | Hybrid and reranked | 81.3% | 95.8% | 79.2% | 57 | 19 |

Recall averages use the four answerable questions. Calls include all six questions and exclude indexing and catalog requests. Both modes abstained on one of the two questions labeled unanswerable. Quick averaged 1.72 seconds and Agent 4.21 seconds with hybrid search. The two release jobs overlapped during the smoke test, so timings are descriptive. The reranker reported 58,028 input tokens for Quick and 176,058 for Agent, in addition to chat and embedding usage. Cache bypass was requested and provider cache status was unavailable.

The [five-result vector comparison](agent-depth.md) reached the same final retrieval recall in Agent. The small public check cannot isolate the contribution of the keyword branch, establish a general quality advantage or predict performance on a large index. For a wider comparison, hold the search limits fixed, include the reranker calls and token usage, and preserve failures separately.
