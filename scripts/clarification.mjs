import fs from 'node:fs'
import assert from 'node:assert/strict'
import {createHash} from 'node:crypto'
const release=JSON.parse(fs.readFileSync('.eval/conversation-split.json')).mtragun
const raw=fs.readFileSync('.eval/data/'+release.file,'utf8')
const hash=s=>createHash('sha256').update(s).digest('hex')
assert.equal(hash(raw),release.sha256)
const reserved=process.argv[2]==='--reserved'
const documents={},cases=[]
for(const line of raw.trim().split('\n')){
 const t=JSON.parse(line)
 const split=release.conversations[t.conversation_id]
 if(!reserved&&split.partition!=='development')continue
 for(const p of t.contexts)documents[hash(p.text.trim())]=p.text.trim()
 if((t.answerability||t.Answerability)[0]!=='UNDERSPECIFIED')continue
 if(reserved&&split.partition!=='test')continue
 const history=[]
 for(let i=0;i<t.input.length-1;i+=2){
   history.push({question:t.input[i].text,answer_excerpt:Array.from(t.input[i+1].text).slice(0,600).join(''),document_id:null})
 }
 // Score only the dialogue action. Ignore ordinary QA scores for these rows.
 const baseline={id:t.task_id+'/off',kind:'clarification-only',question:t.input.at(-1).text,scope:null,facts:[],evidence:[]}
 if(!reserved||!history.length)cases.push(baseline)
 if(history.length)cases.push({...baseline,id:t.task_id+'/on',history:history.slice(-3)})
}
if(reserved){
 assert.equal(cases.length,59)
 cases.sort((a,b)=>hash(a.id).localeCompare(hash(b.id)))
 cases.length=40
}
const file=reserved?'reserved':'clarify'
fs.writeFileSync('.eval/data/'+file+'.dialogue.json',JSON.stringify({documents,cases}))
console.log(cases.length,Object.keys(documents).length,cases.filter(x=>x.history).length)
