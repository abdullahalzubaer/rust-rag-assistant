# Clarification review

These are manual judgments of the dialogue action, independent of factual correctness. IDs use the first four characters of the public MTRAG-UN conversation ID. Each cell gives Quick then Agent. G means generic clarification, T targeted clarification, D unsupported choice of interpretation, B broader coverage, N abstention, A appropriate direct scope. A generic question gets credit for detecting uncertainty but fails specificity. A response can reasonably give an overview when no single choice is required.

| ID | What's missing without history | What the prior turns establish | Off | On |
|---|---|---|---|---|
| 0386 | Actor | Standalone | N/G | — |
| 9ee7 | Season number | Standalone | B/G | — |
| 48d1 | Sport and championship | Standalone | B/G | — |
| e5ca | Actor | A singer is named. The actor is still missing. | D/G | T/T |
| 0ea1 | County | Ventura resolves the county. | D/G | A/A |
| bd43 | Stadium and requested detail | Standalone. Both picked Mercedes-Benz. | D/D | — |
| bc4f | County | Standalone | N/G | — |
| b5b3 | Clinic | Causeway is named but Minneapolis conflicts with the earlier context. Confirm clinic. | D/D | N/N |
| 3199 | Department for local details | CalFresh supplies no department. A general program overview is possible. | B/G | B/G |
| 1875 | Process | Facilitated diffusion is the immediate subject. | N/G | N/N |
| d328 | Partner | Several partners and a hypothetical contribution. Ask which partner. | N/N | T/T |
| b5bc | Product | Twilio and APIs are both in play. | B/G | T/T |
| a8db | Entity | The Slackbot topic is clear. No particular deployed bot is identified. | D/G | N/N |
| 739d | Series | The medical drama does not identify a crime series. | N/N | T/T |
| dadc | Product | Standalone | B/G | — |
| 09df | Comparator | AAA is given, the alternative is unclear. | N/G | T/T |
| eab7 | Star types | T Tauri is a phase. The comparison groups remain unspecified. | N/N | N/N |
| 23c4 | None required for a general answer | The user explicitly broadens beyond pressurization. | N/N | N/N |
| 5a62 | Update | Multiple DNS actions. Quick offered alternatives. Agent declined. | N/G | T/N |

The generic fallback asks for a subject, version or time period regardless of the missing field. Agent also sometimes abstains before noticing an unresolved comparison. The revised planner can ask for one necessary field before retrieval. Keep the existing verifier and the shared resolver fixed. Prefer a targeted question over a generic one, penalize guesses and avoid unnecessary questions on resolved or explicitly general requests. Quick is a repeatability control.

## Development rerun

The prompt was frozen at SHA-256 ceb8a3e1fc794ec9fb932c646152ad4a3888dc795ed68e579d824c29d8ffb010 for backend/src/agent.rs. The same 308 passages and 32 development cases were used twice. The revised Agent asked 25 questions versus 19 initially. Of these, 24 named a relevant detail versus five originally. The other 14 original prompts and one revised prompt were generic. I initially reported six specific original questions in chat. Checking the actual fallback text corrected the count to five.

Agent now asked about the stadium, partner, crime series and star types without history. With history it still missed the clinic conflict, the stellar comparison and the DNS operation. It asked about a possible tutorial despite the established Slackbot topic. Both department questions could be avoided with a general overview. The partner question assumes a contribution that was hypothetical. Quick changed from six to five questions despite unchanged prompts. Single runs include sampling variation.

For independent review use node scripts/review-clarifications.mjs with the saved JSONL path. The frozen test uses one condition per question, supplying up to three prior exchanges where available. Its retrieval pool includes all public passages across the release. Compare modes within this pool. Differences from development also reflect pool size.

## Frozen evaluation

All 40 selected cases completed once per mode. Eight were standalone and 32 used history. Manual review below uses zero-based positions in the generated reserved fixture. A targeted question explicitly requests a relevant missing detail. I excluded generic prompts and requests that appear redundant given the dialogue. This is a single review of visible outputs. It does not measure subsequent recovery or establish a causal gain on reserved data.

| Action | Quick | Agent |
|---|---:|---:|
| Targeted clarification | 18 | 35 |
| Generic clarification | 0 | 1 |
| Possibly redundant clarification | 0 | 2 |
| Direct response | 15 | 0 |
| Abstention | 7 | 2 |

Agent's generic fallback (34) missed the state. At 30 the React SDK was already named, and at 32 the prior discussion suggested assistant performance. Asking which chart (37) and which World Cup edition (38) addressed genuine gaps. At 33 asking which composition was reasonable, but one suggested alternative introduced an unrelated contest. At 9 and 29 abstention was defensible given historical context about German hyperinflation and the court. No further tuning used these outputs.

Quick asked relevant questions at 0, 2–4, 6, 8, 11, 14, 17–18, 20–24, 31, 34 and 37. It offered broader coverage or qualified responses at 1, 19, 25, 26, 28 and 39. At 5, 7, 10, 12, 13, 27 and 38 it selected or generalized over an unspecified subject. At 30 and 32 it attempted a context-specific answer. Quick abstained at 9, 15, 16, 29, 33, 35 and 36.

Every selected item carries the public underspecified label. A balanced negative control is needed to estimate unnecessary questions on ordinary clear requests. The held-out run compares frozen Agent with Quick. Only development compares old and new Agent.

## Clear-question controls

Twelve answerable MTRAG-UN development questions were selected before inference. Six were standalone and six had prior dialogue. Both builds used identical source except agent.rs, the same provider settings, the same 308 development passages and one sequential Agent trial per question. Revised ran first. Requests to resolve history were independent. Indexing is excluded from calls and time.

| Metric | Original | Revised |
|---|---:|---:|
| Direct answers | 12 | 11 |
| Unnecessary questions | 0 | 1 |
| Mean token F1 | 53.6% | 48.7% |
| Mean citation recall | 94.4% | 84.7% |
| Mean seconds | 3.59 | 3.17 |
| Provider calls | 110 | 97 |

The only clarification followed a pricing question. Both inputs included Direct Link in prior turns. Original resolution preserved the name. Revised resolution dropped it before the planner ran. The planner then asked for the service. This does not isolate a planner regression. Token F1 measures reference overlap, and fewer calls include an early exit. Hold deployment until a matched replay fixes the resolved questions for both planners and checks preservation of named subjects separately.

Run node scripts/clear-controls.mjs after generating the development fixture. Use single-mode evaluation on controls.dialogue.json with limit 12 for each build. Compare with node scripts/compare-controls.mjs .eval/controlold.jsonl .eval/clarplan.jsonl.

## Matched planner replay and independent resolver check

Freeze the original run's six standalone rewrites with node scripts/replay-controls.mjs. The script removes all history so both builds receive identical search questions. Each Agent build ran once across the same 12 cases and 308 passages. Compare the logs with node scripts/compare-controls.mjs .eval/replay-controlold.jsonl .eval/replay-clarplan.jsonl.

| Matched replay | Original | Revised |
|---|---:|---:|
| Answers | 12 | 12 |
| Clarifications | 0 | 0 |
| Token F1 | 53.5% | 50.5% |
| Citation recall | 94.4% | 97.2% |
| Mean seconds | 3.26 | 3.07 |
| Provider calls excluding indexing | 97 | 95 |

Both answered the Direct Link pricing question when the name was present. Using the original run's rewrites conditions this comparison on its choices. One pass cannot separate model variability from prompt effects.

Run folio eval-resolver .eval/data/controls.dialogue.json 3 to repeat only the six history cases sequentially. Across three passes, IBM Cloud, Discovery v1 and v2, the Window Preservation Standards Collaborative and Pride and Prejudice survived every time. Direct Link was absent on the first pass and present on the other two. The remaining question about children's activity retained its subject all three times. Two named subjects were already explicit in the latest question. The three history-dependent names survived eight out of nine rewrites. The provider may reuse responses despite cache bypass requests. These counts describe the observed outputs.

Keep deployment on hold pending a separate resolver change and an end-to-end rerun. The replay shows that the planner handles the supplied name, while the independent run reproduces its earlier loss.

## Subject retention

The resolver now checks earlier user questions for a unique active subject, treats corrections as potential follow-ups, and asks about singular references with equally plausible targets. It preserves explicit topic changes. The two builds compared here differed only in conversation.rs.

Generate the original fixture with node scripts/clear-controls.mjs, then use node scripts/resolver-controls.mjs. Run each build with eval-resolver .eval/data/names.dialogue.json 3 and pass the resulting JSONL to scripts/resolver-controls.mjs for inspection. Each build processed six public follow-ups and six synthetic probes three times. The three ambiguous probes compare pairs of products, teams and plans. Three independent questions replace an earlier pricing discussion.

| Check | Original | First revision | Final |
|---|---:|---:|---:|
| Direct Link retained | 0/3 | 2/3 | 3/3 |
| Five other subjects retained | 15/15 | 15/15 | 15/15 |
| Asked which candidate | 9/9 | 6/9 | 9/9 |
| Copied topic switch exactly | 9/9 | 9/9 | 9/9 |

The first revision expanded a single-plan price question to both plans. The final prompt explicitly disallows that expansion. One final Orion/Vega clarification correctly identified both alternatives but switched from English to Chinese. The action score does not check language. These cases were reused for tuning and are regression checks, not independent evidence of generalization.

End-to-end Agent answered all 12 original controls and both extra Direct Link repetitions over the same 308 passages. All three pricing rewrites retained Direct Link. Citation recall was 100%, 66.7% and 66.7%. Run eval mtrag on subject-end.dialogue.json with --limit 14 --live for this sequential check.
