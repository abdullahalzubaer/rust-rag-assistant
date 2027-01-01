# Does a wider first search help Agent?

**Response cache status unknown.** These runs predate the [cache bypass request](evaluation.md#response-caching). Timing and repeatability may reflect provider caching.

On the [six Passau baseline questions](innkube-baseline.md), returning five passages in Agent’s first search closed the observed retrieval gap with Quick. Agent cited a larger share of the references than Quick on the same run. [Per-question measurements](agent-depth.tsv)

| Mode | First recall | Final recall | Citation recall | Mean trial time | Calls | Tokens |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Agent, first 3 (prior run) | 68.8% | 79.2% | 75.0% | 5.40 s | 44 | 33,340 |
| Agent, first 5 | 95.8% | 95.8% | 95.8% | 3.59 s | 39 | 31,304 |
| Quick, first 5 (rerun) | 95.8% | 95.8% | 79.2% | 0.31 s | 12 | 10,024 |

We checked the question records, model IDs, corpus sizes, first queries and the first three ranked chunks across runs. All matched. Later semantic searches returned at most three passages. The time and usage columns cover all six questions and exclude indexing, catalog calls and pauses. The two live batches took 29 and 23 seconds including setup and cleanup. Serving load, caching and variable model outputs can affect timing.

## Which evidence changed?

The four answerable questions contribute equally to mean recall. Agent cited every newly retrieved reference at ranks four and five.

| Question | Extra labeled passages in the first search | Final recall at 3 → 5 initial results |
| --- | --- | --- |
| Lunar phases | One at rank four. A later search had already recovered it in the baseline. | 4/4 → 4/4 |
| Conversation lookup | The second labeled passage at rank four. | 1/2 → 2/2 |
| International transfer | Two at ranks four and five. The earlier run recovered one of them later. | 4/6 → 5/6 |
| Combination therapy | Both passages were already in the first three. | 2/2 → 2/2 |

On the two remaining questions both modes abstained on the app-platform question and answered the mortgage question. The [pooled index includes relevant mortgage text](public-models.md#why-the-abstention-labels-need-review). Passage coverage alone cannot establish that every claim is supported.

## Reproduce

Use the two public commands in the [baseline report](innkube-baseline.md#usage-and-reproduction), adding `--agent-first-k 5` before `--ids` and choosing fresh output names. We used one sequential run per release with the same Qwen4 and Octen deployments. The six cases helped choose this experiment. Keep the app default at three until a fresh sample confirms the effect.
