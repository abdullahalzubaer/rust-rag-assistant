import fs from 'node:fs'
import assert from 'node:assert/strict'
const fixture=JSON.parse(fs.readFileSync('.eval/data/controls.dialogue.json'))
const rows=fs.readFileSync('.eval/controlold.jsonl','utf8').trim().split('\n').slice(1).map(l=>JSON.parse(l))
assert.equal(rows.length,fixture.cases.length)
for(const [i,c] of fixture.cases.entries()){
 assert.equal(c.id,rows[i].id)
 if(c.history.length){
   const q=rows[i].trial.trace.resolution.question
   assert.ok(q)
   c.question=q
 }
 delete c.history
}
fs.writeFileSync('.eval/data/replay.dialogue.json',JSON.stringify(fixture))
