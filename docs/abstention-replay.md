# Why Agent declined ten questions after finding the labeled documents

Follow-up: [Checking the intended subject before accepting a cited draft](question-fit.md).

The [first-turn baseline](standalone-passau.md) had 12 Agent abstentions on answerable questions. We selected all ten for which Agent retrieved at least one chunk of every labeled passage. We held the retrieved excerpts fixed and made a fresh draft from them. Four drafts passed the verifier. **One of those four answered a different question.**

## What we replayed

We deduplicated the recorded hits by document ID and chunk, preserved retrieval order and checked that every labeled passage was present. The deployed Qwen4 model saw only the question and saved excerpts in the normal revision prompt. We validated citation numbers and sent only the cited excerpts to the original verification prompt. We made ten sequential chat calls to draft and seven to verify. No search, re-indexing or automatic retries were needed. Each call [requested cache bypass](evaluation.md#response-caching). The provider supplied no explicit response-cache status.

The baseline stored the last stage reached and the retrieved evidence. It omitted rejected drafts. This replay tests whether the saved text can produce an accepted answer on another attempt. The original research step could call tools, and its intermediate evidence could differ. These observations cannot tell us whether rejecting a particular original draft was justified. The [baseline scores](standalone-passau.tsv) are unchanged.

## Case review

Positions use the eligible first turns in file order, starting at one. “Citation check” means the run ended without a usable cited candidate. “Verification” means the original candidate and revision failed support checks.

| Release and position | Original last stage | Replay | Observation |
| --- | --- | --- | --- |
| MTRAG 16 | Verification | Rejected | The draft covered only part of the worker-node procedure. |
| MTRAG 18 | Verification | Accepted | All three citations matched the reference set. The scope of the opening claim about capital expenses still needs review. |
| MTRAG 20 | Verification | Rejected | The passages discussed trading without establishing the specific foreign-market claim. |
| MTRAG 21 | Citation check | Rejected | The draft described how to ask for records. The question asked when the request was inappropriate. |
| MTRAG 26 | Citation check | Abstained | The draft returned no answer for the requested comparison. |
| MTRAG 30 | Verification | Accepted | The cited passages described how people photograph aircraft. Both matched labeled sources. |
| MTRAG 60 | Citation check | Abstained | The model withheld an answer about the requested ownership percentage. |
| MTRAG 64 | Verification | Accepted, wrong topic | The draft explained service of court papers. The reference concerns procurement categories. One of two citations came from a labeled passage. |
| MTRAG 90 | Citation check | Abstained | A date in the retrieved text describes a housing cutoff. The reference asks for the enactment year. |
| MTRAG-UN 15 | Verification | Accepted | The draft counted six police-dog tasks and acknowledged that the sources give examples. Both cited passages matched the labels. |

Of the six original verification abstentions, four new drafts passed and two were rejected. Of the four original citation-check abstentions, three abstained again and one drafted an answer that verification rejected.

## Next experiment

Keep the verifier strict. First check whether the retrieved chunk actually contains the missing claim. Then test a verifier that checks whether the draft answers the intended question as well as whether citations support it. Use the services question as a regression case for ambiguity. Evaluate that change on fresh cases and keep the original score table separate.
