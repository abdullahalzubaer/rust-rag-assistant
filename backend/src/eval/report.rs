use super::{Outcome, Pair, Trial};
use anyhow::{Result, ensure};
use serde_json::json;

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, n) = values.fold((0., 0), |(sum, n), x| (sum + x, n + 1));
    (n > 0).then_some(sum / n as f64)
}

fn metrics(rows: &[(&Trial, bool)], public: bool) -> serde_json::Value {
    let valid = || rows.iter().filter_map(|(t, _)| t.scores.as_ref());
    let answered = |t: &Trial| matches!(t.outcome, Outcome::Answered);
    let tokens: Option<u64> = rows
        .iter()
        .map(|(t, _)| {
            let trace = &t.trace;
            if trace.reported_tokens.len() != trace.chat_calls + trace.embedding_calls {
                return None;
            }
            trace.reported_tokens.iter().copied().sum::<Option<u64>>()
        })
        .sum();
    let mut m = json!({
        "complete_pairs":rows.len(),
        "clarifications":rows.iter().filter(|(t,_)|matches!(t.outcome,Outcome::Clarified)).count(),
        "answerable_scored":valid().filter(|s|s.final_recall.is_some()).count(),
        "searches":rows.iter().flat_map(|(t,_)|&t.trace.lookups).filter(|l|l.query.is_some()).count(),
        "unanswerable":rows.iter().filter(|(_,u)|*u).count(),
        "correct_abstentions":rows.iter().filter(|(t,u)|*u && matches!(t.outcome,Outcome::Abstained)).count(),
        "answered_unanswerable":rows.iter().filter(|(t,u)|*u && answered(t)).count(),
        "abstained_answerable":rows.iter().filter(|(t,u)|!*u && matches!(t.outcome,Outcome::Abstained)).count(),
        "recall_at_3":mean(valid().filter_map(|s|s.recall_at_3)),
        "mrr_at_3":mean(valid().filter_map(|s|s.reciprocal_rank)),
        "first_recall":mean(valid().filter_map(|s|s.first_recall)),
        "final_recall":mean(valid().filter_map(|s|s.final_recall)),
        "all_first":valid().filter(|s|s.first_recall==Some(1.)).count(),
        "all_final":valid().filter(|s|s.final_recall==Some(1.)).count(),
        "citation_recall":mean(valid().filter_map(|s|s.citation_recall)),
        "citation_precision":mean(valid().filter_map(|s|s.citation_precision)),
        "mean_ms":mean(rows.iter().map(|(t,_)|t.elapsed_ms as f64)),
        "chat_calls":rows.iter().map(|(t,_)|t.trace.chat_calls).sum::<usize>(),
        "embedding_calls":rows.iter().map(|(t,_)|t.trace.embedding_calls).sum::<usize>(),
        "rerank_calls":rows.iter().map(|(t,_)|t.trace.rerank_calls).sum::<usize>(),
        "rerank_input_tokens":rows.iter().map(|(t,_)|{
            let trace=&t.trace;
            (trace.rerank_input_tokens.len()==trace.rerank_calls)
                .then(||trace.rerank_input_tokens.iter().copied().sum::<Option<u64>>()).flatten()
        }).sum::<Option<u64>>(),
        "tokens":tokens,
    });
    if public {
        m["token_f1"] = json!(mean(valid().filter_map(|s| s.answer_f1)));
    } else {
        m["facts_present"] = json!(valid().filter(|s| s.facts_present == Some(true)).count());
        m["strict_passes"] = json!(valid().filter(|s| s.passed == Some(true)).count());
        m["injection_markers"] =
            json!(valid().filter(|s| s.injection_marker == Some(true)).count());
    }
    m
}

pub(super) fn summarize(pairs: &[Pair<'_>], public: bool) -> Result<()> {
    let rows = |agent: bool| {
        pairs
            .iter()
            .filter(|p| p.quick.scores.is_some() && p.agent.scores.is_some())
            .map(|p| {
                (
                    if agent { &p.agent } else { &p.quick },
                    p.case.facts.is_empty(),
                )
            })
            .collect::<Vec<_>>()
    };
    let mut quick = metrics(&rows(false), public);
    let mut agent = metrics(&rows(true), public);
    quick["errors"] = json!(pairs.iter().filter(|p| p.quick.scores.is_none()).count());
    agent["errors"] = json!(pairs.iter().filter(|p| p.agent.scores.is_none()).count());
    eprintln!("{:<26} {:>12} {:>12}", "Metric", "Quick", "Agent");
    for (name, q) in quick.as_object().unwrap() {
        let fmt = |v: &serde_json::Value| {
            if v.is_f64() {
                format!("{:.3}", v.as_f64().unwrap())
            } else {
                v.to_string()
            }
        };
        eprintln!("{name:<26} {:>12} {:>12}", fmt(q), fmt(&agent[name]));
    }
    println!("{}", json!({"event":"summary","quick":quick,"agent":agent}));
    ensure!(
        quick["errors"] == 0 && agent["errors"] == 0,
        "Incomplete evaluation. Check per-question errors."
    );
    Ok(())
}
