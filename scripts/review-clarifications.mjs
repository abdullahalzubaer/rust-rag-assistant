// Display only information needed to review the dialogue action.
import fs from 'node:fs'
import assert from 'node:assert/strict'
const rows=fs.readFileSync(process.argv[2],'utf8').trim().split('\n').map(l=>JSON.parse(l))
const cases=rows.filter(r=>r.case?.id)
assert.equal(cases.length,rows[0].cases)
for(const mode of ['quick','agent']){
 const counts={}
 for(const r of cases){
   const t=r[mode]
   const key=typeof t.outcome==='string'?t.outcome:'error'
   counts[key]=(counts[key]??0)+1
 }
 console.log(mode,counts)
}
for(const [i,r] of cases.entries()){
 console.log(i,r.case.id,r.case.question)
 for(const m of ['quick','agent']){
   const t=r[m]
   console.log(m,t.outcome,t.answer?.answer.slice(0,200))
 }
}
