# Passau baseline · Quick and Agent

**Response cache status unknown.** These runs predate the [cache bypass request](evaluation.md#response-caching). Timing and repeatability may reflect provider caching.

**Use Quick for simple lookups and test Agent when the answer requires a second document.** Agent passed all five synthetic multi-hop questions. On four answerable public questions, Quick found more labeled evidence on average and answered faster. These 11 cases overlap earlier development work and give a baseline for this project. A larger, fresh sample is needed before changing the default mode.

We ran `qwen4-35b-a3b` with `octen-embedding-8b` on InnKube. Each of the 11 case records matched its original FAU counterpart, including the question, expected facts and evidence. We compared the [FAU synthetic panel](model-pilot.md) and [public comparison](public-models.md) using GPT-OSS and the original embedding model. Both models changed in the migration. Provider load and caching also affect timing. [Passau per-question measurements](innkube-baseline.tsv)

## Five synthetic questions

| Deployment | Mode | Strict passes | Mean time | Chat + query embedding calls | Reported tokens |
| --- | --- | ---: | ---: | ---: | ---: |
| FAU | Quick | 0/5 | 1.51 s | 10 | 3,602 |
| FAU | Agent | 5/5 | 4.59 s | 30 | 12,341 |
| Passau | Quick | 2/5 | 0.71 s | 10 | 3,071 |
| Passau | Agent | 5/5 | 2.75 s | 36 | 11,580 |

On Passau, Quick passed both laboratory lookups (065 and 083). It abstained on the reverse lookup and both storage-code questions. Agent retrieved and cited both required files on every question. The [strict test](evaluation.md#reading-the-metrics) checks facts and supporting excerpts.

## Six public questions

| Deployment | Mode | Retrieval recall | Citation recall | Token F1 | Mean time | Chat + query embedding calls | Reported tokens |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| FAU | Quick | 95.8% | 70.8% | 0.261 | 2.14 s | 12 | 10,005 |
| FAU | Agent | 91.7% | 79.2% | 0.317 | 6.19 s | 34 | 21,221 |
| Passau | Quick | 95.8% | 79.2% | 0.394 | 1.43 s | 12 | 10,024 |
| Passau | Agent | 79.2% | 75.0% | 0.374 | 5.40 s | 44 | 33,340 |

Recall and token overlap average four answerable questions. Both Passau modes responded on all four. Latency and usage cover all six. Token F1 measures wording overlap. Citation recall counts labeled passages, and a complete set of citations still needs claim review.

The two retrieval gaps were conversation lookup (Quick found 2/2 labeled passages, Agent 1/2) and international transfer (Quick 5/6, Agent 4/6). On the transfer question, Quick cited four labeled passages and Agent three. A useful next experiment is to check whether Agent would recover those passages with the same first-search depth as Quick. The current limits are three per Agent search and five for Quick.

Both providers and modes abstained on the app-platform question and answered the mortgage question. Both are labeled unanswerable. The [pooled index contains related mortgage evidence](public-models.md#why-the-abstention-labels-need-review). Review the scope of each answer before treating this as an error.

## Usage and reproduction

All 11 pairs completed sequentially without a rate-limit response or model error. The 22 trials recorded 51 chat and 51 query embedding calls and 58,015 reported tokens. Setup added 22 embedding batches (1, 11 and 10) and three catalog requests. One separate catalog check returned HTTP 200 without quota headers. That gives an estimated 128 Passau requests including setup and the check. Setup token totals and remaining quota were unavailable. Token counts are provider-reported and tokenizers differ across deployments.

Use the [evaluation wrapper](evaluation.md) with the default configuration. Each release builds a separate temporary index. The public pools contain 225 and 236 passages. The TSV release names correspond to the pinned files in the wrapper. Keep raw runs private and choose fresh output names on a rerun.

```sh
./scripts/evaluate.sh custom --live --ids 'survey-059,survey-065,survey-079,survey-083,survey-092' > .eval/innkube-custom-replay.jsonl
./scripts/evaluate.sh mtrag --live --ids '3f5fa378239f7475baac89fa40288aaa<::>1,1dcbbeb35d4d25ba1ffb787a9f2080e2<::>1,6af5334fbd010b919d7fa174823abd12<::>1' > .eval/innkube-mtrag-replay.jsonl
./scripts/evaluate.sh mtragun --live --ids 'e64889ce71356d05800b5eaaf36a8149<::>1,c642ef235393cf258d1cc35861d91294<::>1,a9859d1e604fd5a5ce8a4b9f4f251475<::>1' > .eval/innkube-mtragun-replay.jsonl
```
