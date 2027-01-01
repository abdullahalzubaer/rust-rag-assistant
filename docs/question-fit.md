# Checking whether Agent answered the intended question

The [replay](abstention-replay.md) uncovered a draft about serving legal papers for a user asking about types of services. A source could support the draft while saying nothing about the intended subject. The reviewer now checks question fit and citation support separately, in a single request.

## What users see

| Situation | Agent behavior |
| --- | --- |
| Direct answer with supporting citations | Show the answer and source excerpts. |
| Clear question with an off-topic or unsupported draft | Use the existing single revision, optionally search for missing evidence and check the new draft again. Withhold an unsuccessful revision. |
| Missing subject that changes the answer | Ask the user to specify the subject. Suppress the draft and its sources. |
| Clear question with insufficient evidence | Withhold the unsupported answer. |

The drafting model can ask for clarification before review. The reviewer receives the original question, draft and only the cited passages. It must return a recognized fit and a boolean support value. Rust accepts only direct, supported answers. This uses the existing call budget. Clarification ends the current turn. Include the missing details in the next question.

## Ten stored cases, offline

We replayed all ten frozen questions, excerpts and drafts against the Rust HTTP handler with local mock services. We scripted the recorded support decisions and assigned the ambiguous label to the court-services case from the earlier manual review. Three drafted answers were released, the ambiguous one requested clarification and the other six were withheld. We checked that withheld drafts had no sources in the public response. This exercise tests how the backend handles the supplied decisions. It cannot establish how often a live model will choose those decisions.

## Six fresh public questions, live

We tested the verifier in isolation with Qwen4 on the [pinned MTRAG-UN release](evaluation.md#public-datasets-and-sampling). The six questions were absent from the earlier scored runs. Each prompt received the same question, hand-written candidate and one excerpt from a supplied context. We alternated prompt order. We used the final question alone for the three topic-specific follow-ups. The three ambiguous questions are first turns labeled underspecified. No reference answer or expected classification was sent. [Per-question verdicts and usage](question-fit.tsv)

| Question | Prior check | New check | Review |
| --- | --- | --- | --- |
| Binary options | Accepted | Accepted | The draft explains the yes/no position. |
| Unnamed actor’s fitness | Rejected | Rejected | The draft chose an actor preparing for another kind of role. The new check flagged the mismatch but missed the opportunity to clarify. |
| Window preservation collaborative | Accepted | Rejected | The draft describes a real testing activity. The verifier wanted more information about the organization. This is a risk of unnecessary rejection. |
| Unspecified TV season | Accepted | Clarify | The draft picked season ten without the user naming a season. |
| Parts of the ear | Accepted | Accepted | The draft identifies all three parts in the passage. |
| Unspecified Apple product | Accepted | Clarify | The draft picked the Macintosh without the user naming a product. |

**Wrong-topic approvals fell from two to zero** across the three ambiguous cases. **Direct draft approvals fell from three to two** across the clear controls. The new check requested clarification for two of the three ambiguous questions and none of the three clear ones. We replayed the six revised verdicts locally through the HTTP handler. For the two rejected drafts we scripted an empty revision, so the final live abstention rate and revision cost remain unmeasured.

The paired test used 12 sequential chat requests, six per condition, with zero extra calls per verifier decision. Reported tokens rose from 4,095 to 7,223. Two initial rejections in the revised condition would enter the existing revision path. Each can add an embedding, a redraft and another check. No full benchmark scores were changed. This small, deliberately difficult sample cannot establish an overall accuracy gain.

## Cache check

The [Passau API guide](https://faith.pages.fim.uni-passau.de/public-docs/llm-api/) describes image caching. We found no documented response-cache signal for text or vectors. The four earlier probes exposed no explicit cache status. All 12 paired requests used the [bypass directive](evaluation.md#response-caching). The gateway supplied no explicit cache indicator on those trials either. Count these as bypass requested, provider behavior unverified. Provider logs or an explicit response-cache hit indicator are needed to verify misses.
