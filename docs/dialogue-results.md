# Conversation history on public follow-ups

History increased Agent's citation recall by 15.3 percentage points on the first attempt. Quick gained 0.5 points and retained higher recall. Citation recall measures overlap with labeled passages. A human review is needed to establish whether each claim follows from those passages.

## Frozen comparison

[Split builder](../scripts/dialogue.mjs) groups by conversation and assigns previously attempted conversations to development. The test partition contained 14 MTRAG and 376 MTRAG-UN conversations. The experiment included 359 answerable or unanswerable follow-ups with consistent labels and dialogue structure. Both modes searched the same 711 reference passages. History used up to three prior benchmark exchanges with 600 characters per answer. Generated mistakes cannot propagate in this design.

| Mode | History | Citation recall, first | Citation recall, after retry | Mean first attempt seconds | First attempt API calls | First attempt clarifications |
|---|---|---:|---:|---:|---:|---:|
| Quick | Off | 69.6% | 70.5% | 1.54 | 1,077 | 0 |
| Quick | On | 70.1% | 71.1% | 1.92 | 1,391 | 12 |
| Agent | Off | 51.6% | 52.7% | 3.76 | 3,118 | 101 |
| Agent | On | 66.9% | 67.1% | 4.41 | 3,583 | 35 |

Time and calls include all 359 attempts per setting. Calls sum chat, embedding and reranking traces outside index setup. Citation recall uses matched answerable questions only, 253 initially and 272 after retries. On the same 85 unanswerable questions, Quick abstained 57 times without history and 69 with it. Agent went from 48 to 65. Clarifications receive no abstention credit.

Of 1,436 trials, 18 returned malformed JSON and five failed the resolver schema. [Retry preparation](../scripts/dialogue-retry.mjs) retained the entire pool and selected only failed modes. One sequential retry recovered 21. MTRAG-UN tasks 5989c7715ee905992c8b1628e409713b turn 3 (Quick off) and 1c08aa378733def5dd9e325f6714d526 turn 8 (Agent on) again returned malformed JSON. Original and retry logs remain separate under .eval/.

## Clarification review

Manual inspection of answerable cases exposed three distinct behaviors. Treat these examples as diagnostics and keep them out of tuning.

- MTRAG dc1aaac0 turn 3 explicitly names an IRA. Agent asked whether the user meant a 401(k). The question supplies enough detail to explain IRAs.
- MTRAG 0208bf26 turn 6 switches to “human guinea pig”. The resolver carried over the earlier discussion of eating guinea pigs and asked about diet. The reference covers the metaphor for an experimental subject.
- MTRAG 4175fcce turn 6 asks “Is it free?” after discussing several cloud types. Asking which service the user means is defensible even though the reference selects VPC.

## Underspecified development protocol

Run node scripts/clarification.mjs after freezing the split. It pools passages from MTRAG-UN development conversations, including distractors. Compare both modes on 19 UNDERSPECIFIED tasks. Only the 13 with prior dialogue support paired history comparisons. The other six share one baseline per mode. Count clarify outcomes and inspect whether the question identifies the missing detail. Ignore default QA scores because the fixture deliberately omits answer keys. The frozen split contains 59 underspecified test questions. After freezing the planner, select 40 by ascending SHA-256 of case ID with node scripts/clarification.mjs --reserved. See the [turn-level review](clarification-review.md).
