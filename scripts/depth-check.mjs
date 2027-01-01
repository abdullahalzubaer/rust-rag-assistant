import fs from 'node:fs'
import assert from 'node:assert/strict'
const rows=file=>fs.readFileSync(file,'utf8').trim().split('\n').map(l=>JSON.parse(l))
const suite=JSON.parse(fs.readFileSync('.eval/data/fresh.dialogue.json'))
const pair=rows('.eval/fresh-autorun.jsonl').find(r=>r.case?.evidence.length===8)
assert.equal(pair.case.id,suite.cases.at(-1).id)
const selected={...suite.cases.at(-1),question:pair.agent.trace.resolution.question,history:[],retry_mode:'agent'}
assert.ok(selected.question)
fs.writeFileSync('.eval/data/depth.dialogue.json',JSON.stringify({documents:suite.documents,cases:[selected]}))
if(process.argv[2]){
 for(const path of process.argv.slice(2)){
  const [header,row]=rows(path)
  assert.equal(row.id,selected.id)
  const t=row.trial
  console.log(path,header.first_search_k,t.trace.lookups.map(l=>l.hits.length),t.scores.final_recall,t.scores.citation_recall,t.scores.answer_f1,t.elapsed_ms,t.answer.answer.slice(0,95))
 }
}
