# Quick versus Agent · first-turn pilot

**Response cache status unknown.** These runs predate the [cache bypass request](evaluation.md#response-caching). Timing and repeatability may reflect provider caching.

**Historical FAU results.** For the active provider and index, see [Passau configuration](models.md).

The [five-model follow-up](model-pilot.md) uses held-back synthetic questions that require evidence from two files.

**Finding.** On this small reference pool, Quick already found a labeled passage at rank one on every completed answerable public question. Agent occasionally recovered additional evidence after its own first query, but it took longer and did not surpass Quick on final evidence recall. These results concern retrieval. They do not establish which mode writes more accurate answers.

## Public results

| Dataset and mode | Recall@3 | Final recall | Citation recall | Reference token F1 | Mean time | Total tokens |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| MTRAG-UN 2026 · Quick | 86.7% | 98.7% | 67.6% | 0.256 | 2.14 s | 23,455 |
| MTRAG-UN 2026 · Agent | 86.7% | 92.4% | 65.0% | 0.282 | 6.43 s | 50,781 |
| MTRAG 2025 · Quick | 100% | 100% | 90.0% | 0.479 | 2.52 s | 10,317 |
| MTRAG 2025 · Agent | 100% | 100% | 90.0% | 0.478 | 5.29 s | 17,603 |

- **MTRAG-UN** — Attempted all 16 eligible questions. The first run completed 12 pairs. FAU throttled embedding requests on three pairs and one Agent response failed validation. After a cooldown, both modes repeated those four questions. Three more pairs completed. The remaining Quick response failed validation. The table covers 15 pairs, including 13 answerable questions and two on which both modes correctly abstained. Agent also abstained on one answerable question.
- **MTRAG** — Attempted the first eight of 96 eligible questions in release order after a rate-limited setup attempt. Two Quick outputs failed validation. The table covers six pairs, including five answerable questions and one on which both modes correctly abstained.

The paired averages exclude incomplete pairs, which can favor the mode that failed. Retrieval and citation scores use answerable questions only. Time and tokens cover both answerable and unanswerable pairs, excluding setup, failed pairs and superseded attempts. Timing can vary with provider load and caching.

The [measurement file](evaluation-pilot.tsv) contains completed pairs. A true value under `rerun` identifies a pair that replaced an incomplete attempt. The following cases have no complete pair.

| Release | Task ID | Quick | Agent |
| --- | --- | --- | --- |
| MTRAG-UN | `1648261b77139eed52143c5139374677<::>1` | Invalid response on retry | Answered on retry |
| MTRAG | `c5518952b78b171de2d5b9317103ba62<::>1` | Invalid response | Answered |
| MTRAG | `2f484ad8f3baf91136f040855892c82e<::>1` | Invalid response | Answered |

## Custom regression pilot

Both modes passed 10 of the first 11 synthetic questions, including two correct abstentions. These 11 cover all seven categories. The full 100-question fixture passed automated validation and awaits independent review. FAU rate-limited the sixth question, so the Docker run resumed at offset five after a cooldown.

| Mode | Final recall | Citation recall | Mean time | Total tokens |
| --- | ---: | ---: | ---: | ---: |
| Quick | 94.4% | 88.9% | 1.11 s | 9,431 |
| Agent | 94.4% | 88.9% | 3.84 s | 23,061 |

On `survey-002`, Agent recovered the missing locker evidence on a second lookup. Quick found both pieces immediately. On `survey-006`, both modes found the Alder crew supervisor’s name and abstained. Agent kept rephrasing the question. We replayed this case in the follow-up experiment below.

## Follow-up searches using discovered names

We changed only the Agent research instructions. When a passage identifies an entity but leaves a fact unresolved, Agent now gets a prompt to search for the exact name plus the missing fact. Both builds allowed up to three planned searches, two follow-up tools and the same verification and revision budget. We ran the original build first, then the revised build after a cooldown. FAU returned HTTP 429 on the fifth baseline case (`survey-097`), so we compared only the first four completed cases. Calls ran sequentially. [Per-case queries and measurements](follow-up.tsv)

| Case | Original Agent | Revised Agent | Evidence check |
| --- | --- | --- | --- |
| 006 · development replay | Abstained | Abstained | Both repeated the original search without using the supervisor’s name. |
| 027 · employer | Abstained | Passed | The follow-up used Bea. The crew log and assignment support Cairn Lab. |
| 041 · serial number | Abstained | Passed | The locker record identifies Bea. The crew log links Bea to BX-330. |
| 053 · locker | Failed | Failed | Both gave the sampler serial CX-131 for Chen’s locker. The assignment says D-49. |

Agent passed 0/3 then 2/3 previously untested questions. Both wins involved the same person and documents, so they give limited evidence of generalization. Across all four cases, mean final evidence recall rose from 50% to 79.2%. Chat plus embedding calls rose from 23 to 26, with 6,967 versus 8,988 reported tokens, excluding indexing and Quick. Each build ran once. Keep the prompt provisionally and test other crews before drawing conclusions.

## What to check next

- In the 2026 sample, both modes retrieved identical average coverage at depth three. Quick got two more results immediately. Agent relied on planning and extra searches. Repeat with matched retrieval budgets and a larger corpus before choosing a default.
- In a spot check of task `203b3547bf1f92479324ce711a6b881d<::>1`, both modes identified the winning side and cited text that directly supported it. The longer reference included other details, so both got low lexical overlap. Inspect claim support before interpreting token F1.
- Keep failures visible. Check response format and citation validation errors before changing retrieval. Evaluate conversational turns only after adding history support.

## Reproduction

See the [protocol and commands](evaluation.md) and [per-question measurements](evaluation-pilot.tsv). The run used Folio’s evaluation changes on top of `4535949`, with 1,500-character chunks, 180-character overlap, cosine search, and the same FAU models for both modes (`gpt-oss-120b` and `Qwen/Qwen3-Embedding-4B`). The 2026 run used the native Rust debug build and the 2025 run used Docker’s release build. Compare modes within each release. The wrapper verifies the pinned files from [IBM’s repository](https://github.com/IBM/mt-rag-benchmark/tree/e0970de1b1207c2a9506adf238e6e1a22037e38a).

These are small, local first-turn experiments. The compact corpus, exclusion of failed pairs and use of a single run per completed pair limit generalization. No scores here are official benchmark submissions.
