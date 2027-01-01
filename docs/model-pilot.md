# Five-model multi-hop pilot

**Response cache status unknown.** These runs predate the [cache bypass request](evaluation.md#response-caching). Timing and repeatability may reflect provider caching.

**Historical FAU results.** For the active provider and index, see [Passau configuration](models.md).

We used the [synthetic survey](../backend/src/eval/custom.json) to check whether Agent follows a name across two documents. The [case measurements](model-pilot.tsv) include the searches, answers, cited files and request counts. The following IDs identify the historical FAU deployments.

## Five held-back questions

GPT-OSS Agent was the only configuration to pass all five questions. It averaged 4.59 seconds and six provider calls per question. Quick used two calls per question and earned zero strict passes across the panel.

| Model | Quick passes | Agent passes | Agent errors | Mean Agent time on complete pairs | Agent calls on complete pairs |
| --- | ---: | ---: | ---: | ---: | ---: |
| GPT-OSS | 0/5 | 5/5 | 0 | 4.59 s | 30 |
| Qwen | 0/5 | 3/5 | 0 | 42.49 s | 29 |
| DeepSeek | 0/5 | 1/5 | 4 | 4.20 s (one pair) | 9 |
| Gemma | 0/5 | 2/5 | 0 | 2.68 s | 32 |
| Granite | 0/5 | 0/5 | 1 | 0.67 s (four pairs) | 18 |

Pass counts use all five scheduled questions per mode. Errors occupy a slot and are listed separately. Of 25 scheduled comparisons, 20 produced both outputs. Read the DeepSeek timing alongside its three 90-second timeouts. Granite Agent failed validation on 092. On 079 it supplied the correct supervisor and locker but cited only the assignment. On 065 it gave an unsupported laboratory name.

These are five synthetic questions from one small library, deliberately chosen to require a second lookup. Single runs are sensitive to provider load and caching. Keep GPT-OSS as the baseline and check a broader sample with standalone questions and missing evidence before changing the default.

## Compatibility check

On development case `survey-006`, the crew log identifies Amir and the assignment record links him to Lantern Lab. All four candidates returned parseable output in both modes. Quick abstained for all four.

| Candidate | Agent result |
| --- | --- |
| Qwen | Searched for Amir, answered Lantern Lab and cited both documents. |
| DeepSeek | Abstained after three planned searches. |
| Gemma | Abstained after two planned searches. |
| Granite | Found Lantern Lab but cited only the assignment. The missing log establishes who supervised the crew. |

Passing the response parser shows that the model completed the exchange. A model can accept tool definitions and still decide to answer or abstain without calling a tool.

## Targeted failure replay

We replayed only the five affected questions using the original models and prompts. Each replay ran both modes sequentially. The evaluator now records the current step, a short failure label and bounded finish reasons. Raw provider messages and private reasoning are omitted from these diagnostic fields. The original pilot scores above remain the first-attempt results.

| Model and case | Original Agent | Replay |
| --- | --- | --- |
| DeepSeek 059 and 065 | 90 s timeout | Both timed out on the planner's first request before search. |
| DeepSeek 079 | Invalid planner output | Timed out during planning. The original trace lacks a finish reason, so its specific validation failure remains unknown. |
| DeepSeek 083 | 90 s timeout | Answered correctly with both citations. |
| Granite 092 | Invalid answer | Malformed JSON in the revision after two searches. All four responses had a normal stop reason. |

Quick completed all five retries. DeepSeek succeeded on the same question that timed out earlier, so the trace alone cannot distinguish queuing, generation time and network delays. The client timeout is 90 seconds per request and the Agent deadline is 150 seconds overall. The Granite replay isolates a parsing failure before the revised draft could undergo citation checks. The parser still rejects malformed drafts. The [local tests](../backend/src/eval/tests.rs) distinguish truncated JSON, wrong field types and invalid citation numbers.

The [public comparison](public-models.md) covers the three configurations that completed the original synthetic panel without Agent errors.

## Comparison protocol

We selected five previously unscored questions before running the panel. Each uses a different crew. Cases 059, 065, 079, 083 and 092 cover reverse lookup, employer lookup and locker codes. They reuse templates from development. All runs used the same 20 documents, embedding model, chunking, search limits and revised follow-up prompt. Quick and Agent ran sequentially. A strict pass requires the expected facts and citations covering all labeled evidence without unrelated sources.

The original FAU presets are archived here. The current [evaluation wrapper](evaluation.md#compare-language-models) uses InnKube IDs.

- `gpt-oss` used `gpt-oss-120b`
- `qwen` used `Qwen/Qwen3.6-35B-A3B-FP8`
- `deepseek` used `deepseek-ai/DeepSeek-V4-Flash-0731`
- `gemma` used `RedHatAI/gemma-4-31B-it-FP8-block`
- `granite` used `ibm-granite/granite-4.1-3b`

## Reliability and scoring

For example, case 079 asks who supervised the tin sampling and which locker held their kit. The sampling log gives Eli and sampler serial EX-155. The assignment gives locker F-58. A complete answer needs Eli, F-58 and both sources. A citation for the serial number alone cannot justify a locker code.

The [paired measurements](model-pilot.tsv) use complete Quick and Agent pairs only. See [incomplete attempts](model-pilot-errors.tsv) for service errors and their counterparts. We stopped on HTTP 429 from the embedding endpoint and repeated the affected pair after a cooldown. This affected GPT-OSS on 065 and Qwen on 079. For each rerun, both modes started over. Call counts include chat and query embeddings for scored trials. They exclude catalog requests, corpus indexing and interrupted attempts. Times include provider latency and search, excluding setup and cooldowns.

DeepSeek Agent hit the 90-second client timeout during planning on 059, 065 and 083. On 079, its first response failed validation. All four stopped before the first search. Quick abstained on each. On 092 Agent completed the question successfully. These failures limit deployment reliability even though the compatibility check completed. The logs do not establish the underlying cause.
