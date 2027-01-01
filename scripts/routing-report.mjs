import fs from 'node:fs'
import assert from 'node:assert/strict'
const read=file=>fs.readFileSync(file,'utf8').trim().split('\n').map(l=>JSON.parse(l)).filter(r=>r.case)
const [before,after]=process.argv.slice(2).map(read)
assert.equal(after.length,8)
assert.deepEqual(before.map(r=>r.case),after.map(r=>r.case))
const counts={search:0,ranking:0,selection:0,cited:0}
for(const r of after){
 assert.ok(['agent','quick'].includes(r.quick.trace.auto_mode))
 assert.equal(r.quick.trace.auto_mode,r.agent.trace.auto_mode)
 const hits=new Set(r.agent.trace.lookups.flatMap(l=>l.hits.map(p=>p.name)))
 const pool=new Set(r.agent.trace.candidate_pools.flat())
 for(const [id] of r.case.evidence){
   const stage=r.agent.answer.sources.some(s=>s.name===id)?'cited':hits.has(id)?'selection':pool.has(id)?'ranking':'search'
   counts[stage]++
 }
 console.log(r.quick.trace.auto_mode,r.agent.trace.auto_mode,r.case.question.slice(0,39))
}
console.log(counts)
for(const [title,rows] of [['original',before],['revised',after]]){
 for(const mode of ['quick','agent','auto']){
   if(title==='original'&&mode==='auto')continue
   const trials=rows.map(r=>r[mode==='auto'?r.quick.trace.auto_mode:mode])
   const mean=f=>trials.reduce((sum,t)=>sum+f(t),0)/trials.length
   console.log(title,mode,mean(t=>t.scores.answer_f1),mean(t=>t.scores.citation_recall),mean(t=>t.elapsed_ms),mean(t=>t.trace.chat_calls+t.trace.embedding_calls+t.trace.rerank_calls)*trials.length)
 }
}
