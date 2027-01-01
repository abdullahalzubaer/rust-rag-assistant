# Choosing a search mode

Auto is opt-in. The server checks the resolved question for comparison phrases, selected multi-part cues in English and German, or multiple question marks. It runs Agent on a match and Quick otherwise. The desktop and mobile chat show the actual choice. There is no separate classification call. Manual modes bypass routing.

## Citation diagnosis

In the three Direct Link runs, all three reference passages were in the first three results each time. The uncited passage in two runs was first or second. All three texts include the billing-switch instructions, so passage-level recall penalizes omitting overlapping evidence. Adding redundant citations would not establish better support.

## Eight development questions

The public answerable cases use 308 pooled MTRAG-UN development passages. They were selected before running the new comparison, with no change to the original held-out scores. Both modes ran on each case. Auto replays the measured branch using the logged decision on the resolved question. The two modes agreed on all route choices. Seven were Quick and one was Agent. Calls exclude collection setup.

| Run | Token F1 | Mean citation recall | Mean seconds | Provider calls |
|---|---:|---:|---:|---:|
| Original Quick | 48.9% | 95.3% | 1.79 | 32 |
| Original Agent | 48.7% | 95.3% | 3.60 | 76 |
| Repeat Quick | 45.8% | 95.3% | 1.69 | 32 |
| Agent with expanded citation instructions | 44.0% | 95.3% | 3.74 | 76 |
| Auto replay on second run | 45.5% | 95.3% | 2.05 | 38 |

The citation instructions failed to improve recall and were removed before final deployment. Quick also varied between runs. F1 measures answer overlap and is sensitive to phrasing. Auto estimates combine measured trials, excluding browser overhead. Seven questions had complete Agent citation coverage. On the index fund comparison three of eight reference passages entered the candidate pool but fell outside the returned results across all searches. Agent cited the other five.

Reproduce with node scripts/fresh-controls.mjs after preparing the development split and clarification fixture. Run the paired evaluator on fresh.dialogue.json with limit 8. Use scripts/routing-report.mjs with the two JSONL outputs. The candidate trace stores passage identifiers for evaluation only.

## Depth diagnostic

Freeze the resolved index fund question and remove history using node scripts/depth-check.mjs. Run the single Agent fixture depth.dialogue.json twice with --agent-first-k 5 and 8. Pass both result paths to the same script. Each run searched three times. Both found and cited seven of eight reference passages, with a different missing passage each time. Latency was 5.14 versus 6.26 seconds. This single diagnostic cannot isolate planning variability. Keep five in production. The CLI accepts depths one through eight for evaluation.

## Browser verification

A synthetic scoped document exercise covered Quick via Auto, a local repeat, a simpler follow-up, a comparison via Auto, manual Agent and a German follow-up. Both routes showed citations. In early checks Agent asked which document was meant even with a file selected. The selected-file path now searches before requesting clarification. Existing later evidence checks remain available.

A second live chat compared Orion and Vega. Agent asked which team the user meant in English and accepted “Orion” alone, returning the correct lead with a citation. This single exchange does not resolve the earlier language-switch reliability issue.
