import fs from 'node:fs'
import assert from 'node:assert/strict'
const fixture=JSON.parse(fs.readFileSync('.eval/data/controls.dialogue.json'))
const read=file=>fs.readFileSync(file,'utf8').trim().split('\n').map(l=>JSON.parse(l))
const [base,...before]=read(process.argv[2])
const [updated,...after]=read(process.argv[3])
assert.deepEqual(base,updated)
for(const rows of [before,after]){
 assert.deepEqual(rows.map(r=>r.id),fixture.cases.map(c=>c.id))
 assert.ok(rows.every(r=>r.mode==='agent'&&r.trial.scores))
 const trials=rows.map(r=>r.trial)
 const mean=f=>trials.reduce((sum,t)=>sum+f(t),0)/trials.length
 console.log({
  clarifications:trials.filter(t=>t.outcome==='clarified').length,
  answers:trials.filter(t=>t.outcome==='answered').length,
  f1:mean(t=>t.scores.answer_f1),recall:mean(t=>t.scores.citation_recall),
  ms:mean(t=>t.elapsed_ms),calls:mean(t=>t.trace.chat_calls+t.trace.embedding_calls+t.trace.rerank_calls)
 })
}
for(const [i,c] of fixture.cases.entries()){
 console.log(c.question)
 for(const rows of [before,after])console.log(rows[i].trial.outcome,rows[i].trial.answer.answer.slice(0,125))
}
