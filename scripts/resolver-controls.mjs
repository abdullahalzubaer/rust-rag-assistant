import fs from 'node:fs'
import assert from 'node:assert/strict'
const fixture=JSON.parse(fs.readFileSync('.eval/data/controls.dialogue.json'))
const cases=fixture.cases.filter(c=>c.history.length)
const pricing=cases.at(-1)
assert.ok(pricing.history.some(h=>h.question.includes('Direct Link')))
const turn=question=>({question,answer_excerpt:'',document_id:null})
const probes=[
 ['two-products','Can I upgrade it?', 'Compare Atlas and Boreal. Both have upgrade options.'],
 ['two-teams','Who leads the team?', 'Compare the Orion and Vega teams.'],
 ['two-plans','How much does it cost?', 'Compare the Basic and Premium plans.'],
 ['new-book','Who wrote Frankenstein?'],
 ['new-service','How do I configure Amazon S3?'],
 ['new-country','What is the capital of Portugal?']
]
for(const [id,question,prior] of probes){
 cases.push({...pricing,id,question,history:prior?[turn(prior)]:pricing.history})
}
fs.writeFileSync('.eval/data/names.dialogue.json',JSON.stringify({documents:{},cases}))
const full=JSON.parse(fs.readFileSync('.eval/data/controls.dialogue.json'))
for(const attempt of [2,3])full.cases.push({...pricing,id:pricing.id+'/repeat-'+attempt})
fs.writeFileSync('.eval/data/subject-end.dialogue.json',JSON.stringify(full))
if(process.argv[2]){
 const rows=fs.readFileSync(process.argv[2],'utf8').trim().split('\n').map(l=>JSON.parse(l))
 assert.equal(rows.length,cases.length*3)
 const targets=[/IBM Cloud/i,/child/i,/Discovery.*v1.*v2/i,/Window Preservation Standards Collaborative/i,/Pride and Prejudice/i,/Direct Link/i]
 for(const [i,c] of cases.entries()){
   const results=rows.filter(r=>r.id===c.id)
   assert.deepEqual(results.map(r=>r.attempt),[1,2,3])
   const ok=results.filter(({action:a})=>i<6?targets[i].test(a.question):i<9?Boolean(a.clarify):a.question===c.question)
   console.log(c.id,ok.length,results.map(r=>Object.values(r.action)[0]).join(' | '))
 }
}
