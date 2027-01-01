# Passau standalone benchmark

**Response cache status unknown.** These runs predate the [cache bypass request](evaluation.md#response-caching). Timing and repeatability may reflect provider caching.

**Keep Quick as the baseline for standalone questions.** On 100 answerable questions with completed results in both modes, Quick retrieved 95.9% of the labeled evidence and cited 83.7%. Agent retrieved 93.4% and cited 76.2%. Quick also used fewer calls and averaged 1.18 seconds per question. Agent averaged 3.77 seconds.

[Per-question measurements](standalone-passau.tsv) · [Evaluation protocol](evaluation.md) · [Earlier six-question run](innkube-baseline.md)

## Coverage and reliability

All 112 eligible questions were attempted. We used the first attempt for each unique question, including six unchanged Passau pilot pairs. Of 106 fresh questions, 103 had complete pairs. The separate five-result Agent experiment is excluded.

| Release | Eligible | Complete pairs | Answerable pairs | Unanswerable pairs | Agent errors |
| --- | ---: | ---: | ---: | ---: | ---: |
| MTRAG | 96 | 94 | 87 | 7 | 2 |
| MTRAG-UN | 16 | 15 | 13 | 2 | 1 |
| **Total** | **112** | **109** | **100** | **9** | **3** |

Quick completed 112/112 trials. Agent completed 109/112. Three Agent responses failed JSON parsing before scoring. The affected questions were MTRAG 37 (planning), MTRAG 94 (verification) and MTRAG-UN 14 (research). One additional attempt per affected case is described below. Failures count against reliability. We excluded both halves of these three comparisons from the paired averages and preserved the Quick results in the TSV.

## Recovery with one retry

Each of the three incomplete cases received one paired retry with the original settings. The initial resume picked up MTRAG 37 because it lacked two scores. After the same planning failure recurred, the background run skipped any saved ID. We then selected just the other two incomplete IDs with one attempt each. Each retry reruns both modes so their results form a pair. This is a batch recovery policy for this run. The Rust client makes no automatic JSON repair call.

MTRAG 94 and MTRAG-UN 14 recovered. MTRAG 37 failed again. That leaves **111/112 complete pairs** after recovery. Replacing only the two incomplete pairs produces 102 answerable comparisons. Quick vs Agent retrieval recall was 96.0% vs 93.2%, citation recall 83.3% vs 75.5%, and token F1 0.452 vs 0.415. The comparative conclusion holds. [Recovered pairs](standalone-retries.tsv)

## Answerable questions

| Sample | Mode | First retrieval recall | Final retrieval recall | Citation recall | Reference token F1 |
| --- | --- | ---: | ---: | ---: | ---: |
| MTRAG, 87 | Quick | 95.5% | 95.5% | 84.0% | 0.448 |
| MTRAG, 87 | Agent | 88.4% | 94.2% | 76.8% | 0.414 |
| MTRAG-UN, 13 | Quick | 98.7% | 98.7% | 82.1% | 0.524 |
| MTRAG-UN, 13 | Agent | 87.2% | 88.5% | 71.8% | 0.458 |
| Combined, 100 | Quick | 95.9% | 95.9% | 83.7% | 0.458 |
| Combined, 100 | Agent | 88.2% | 93.4% | 76.2% | 0.419 |

We weighted each answerable question equally. Abstentions received zero for citation and answer overlap. Quick answered 93/100 and Agent 88/100. Among the 85 questions both answered, citation recall still favored Quick (91.4% vs 87.1%). On the 96 fresh answerable pairs, citation recall was 83.9% vs 76.2%.

| Per-question metric | Quick higher | Tie | Agent higher | Mean difference, Agent minus Quick (95% interval) |
| --- | ---: | ---: | ---: | ---: |
| Final retrieval recall | 15 | 83 | 2 | −2.5 pp [−5.7, +1.3] |
| Citation recall | 24 | 69 | 7 | −7.5 pp [−13.7, −1.7] |
| Reference token F1 | 59 | 7 | 34 | −0.038 [−0.070, −0.007] |

Intervals use 10,000 paired question resamples with replacement, taking the 2.5th and 97.5th percentiles. They reflect sensitivity to the question sample. They omit variation from repeated model generations, shared documents and server load. The retrieval interval includes zero. We saw a clearer difference in citation coverage than in retrieval. Token F1 measures wording overlap and cannot establish factual accuracy.

## Where Agent gained and lost evidence

Agent follow-ups increased labeled evidence coverage on 13 questions and brought nine of those to full coverage. Quick retrieved all labeled passages on 90 questions. Agent did so on 71 in the first search and 80 by the end. Agent starts with three passages per search and Quick takes five. This comparison measures the deployed modes together with their different search settings.

Agent abstained on 12 answerable questions. On ten of them, Agent had retrieved all labeled passages. Six of those ten reached the verifier, which rejected both drafts. The other four ended at the citation check. Passage IDs can match even when a chunk lacks a required detail. Review draft support before weakening the verifier.

## Manual review

The [fixed-passage replay](abstention-replay.md) examines ten Agent abstentions separately. It leaves all original trials intact.

We inspected the question, answers, retrieved excerpts and cited sources on all nine unanswerable labels and all 11 answer-versus-abstention disagreements. The observations below concern evidence available in this run. They leave the dataset labels intact. Positions count eligible questions in release order, starting at one. Use the TSV to map each position to an ID.

**Unanswerable labels.** Both modes abstained on the same eight of nine. MTRAG 1, 28, 33, 41, 91 and 93 lacked support for the requested event, count, procedure, product comparison, geographic comparison or reporting requirement in the inspected hits. MTRAG-UN 4 and 11 lacked the requested historical date and operating-system comparison. MTRAG 50 was the exception. Both cited a pooled Canadian mortgage passage on the debt question. The text discussed the scenario, but its jurisdiction and time limit generalization. Quick and Agent interpreted that constraint differently. Keep the 8/9 label score separate from a judgment about unsupported claims.

**Answerable disagreements.** Quick alone responded eight times and Agent alone three times. The cited material explains why counting responses can overstate quality.

| Release and position | Responded | Evidence review |
| --- | --- | --- |
| MTRAG 16 | Quick | The cited worker-node instructions include resource checks and diagnostic commands. Agent found the labeled passages and declined after verification. |
| MTRAG 18 | Quick | The excerpts distinguish donated time from expenses. The opening categorical answer goes further than the evidence about capital costs. |
| MTRAG 20 | Quick | The cited discussion includes a student anecdote and brokerage information. The scope of the answer needs qualification. |
| MTRAG 30 | Quick | A retrieved passage explicitly describes ground-to-air photography. Both modes found it. Agent withheld the answer after verification. |
| MTRAG 42 | Agent | Agent recovered the labeled government website passage missed by Quick. Cited text supports the suffixes and HTTPS checks. |
| MTRAG 52 | Quick | The excerpts describe co-signing exposure. The question leaves ownership and borrowing arrangements unclear. |
| MTRAG 62 | Agent | Dialog-node and client-side instructions support Agent’s workflow. Both modes had retrieved the labeled material. |
| MTRAG 64 | Quick | Quick answered about serving legal papers. The reference asks about categories of services in procurement. Agent retrieved the reference and declined. |
| MTRAG 78 | Quick | The example in the citations starts with a much larger sum than the question asks about. Quick flagged the mismatch. |
| MTRAG 89 | Agent | The cited table distinguishes static and dynamic secrets. Agent qualified the comparison by use case. |
| MTRAG-UN 15 | Quick | Cited examples support multiple police-dog tasks. The exact count depends on how related tasks are grouped. |

We also checked the four cases where both answered and Agent had higher citation recall (MTRAG 51, 54 and 96, MTRAG-UN 1). The extra passages often repeated an existing fact, such as the largest employer. More reference coverage does not automatically improve an answer. This was one reviewer’s qualitative audit of selected cases.

## Cost and reproducibility

| 109 matched questions | Quick | Agent |
| --- | ---: | ---: |
| Mean time | 1.18 s | 3.77 s |
| Chat calls | 109 | 389 |
| Query embedding calls | 109 | 367 |
| Reported tokens | 208,159 | 548,929 |

The matched trials used 974 calls. Counting the six pilot pairs, failures, and all retries gives 1,009 query-time attempts and 782,809 reported tokens. Indexing and model catalogs add an estimated 188 requests, for approximately 1,197 overall. Of these, about 1,118 were fresh and the rest came from the prior pilot. No HTTP 429 responses were recorded.

The [pinned releases and filter](evaluation.md#public-datasets-and-sampling) contain 103 answerable and nine unanswerable first turns. We used separate pooled collections of 225 and 236 passages and the Passau defaults (Qwen4, Octen, 4,096 dimensions, 1,500-character windows with 180 overlap). The evaluator alternated which mode ran first inside each batch. Run the wrapper for each release with the IDs in the TSV using the default search depth and separate output files. Positions are release-specific. Each row represents the first trial for a question and mode. Blank quality values indicate inapplicable measures or an error. Query time excludes indexing. Keep raw retrieved text in ignored local storage.

This is a local first-turn evaluation using pooled passages. It does not evaluate the full public corpora or conversational turns. Before increasing the search budget, test whether better planning and verification can preserve answers already supported by the initial evidence. Reserve new questions for a final check.
