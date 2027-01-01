// Keep the original retrieval pool intact, even for a single failed trial.
import fs from 'node:fs'
import assert from 'node:assert/strict'
const [log,fixture,destination]=process.argv.slice(2)
assert.ok(destination?.endsWith('.dialogue.json'),'Expected original.jsonl test.dialogue.json retry.dialogue.json')
const {documents,cases}=JSON.parse(fs.readFileSync(fixture,'utf8'))
const [header,...lines]=fs.readFileSync(log,'utf8').trim().split('\n').map(line=>JSON.parse(line))
assert.equal(header.event,'run')
assert.equal(header.cases,cases.length)
assert.equal(header.documents,Object.keys(documents).length)
const rows=lines.filter(r=>r.case?.id)
assert.equal(rows.length,cases.length)
const retries=[]
for(const [i,row] of rows.entries()){
  const original=cases[i]
  assert.deepEqual({...row.case,history:row.case.history??[]},{...original,history:(original.history??[]).map(t=>({clarification_requested:false,...t}))})
  for(const mode of ['quick','agent']){
    if(row[mode].scores===null){
      assert.ok(row[mode].outcome.error)
      retries.push({...original,retry_mode:mode})
    }
  }
}
assert.ok(retries.length)
fs.writeFileSync(destination,JSON.stringify({documents,cases:retries}),{flag:'wx'})
console.log(retries.length,'single-mode retries over',header.documents,'documents')
