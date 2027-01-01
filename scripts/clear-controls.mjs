import fs from 'node:fs'
import assert from 'node:assert/strict'
import {createHash} from 'node:crypto'
const release=JSON.parse(fs.readFileSync('.eval/conversation-split.json')).mtragun
const hash=s=>createHash('sha256').update(s).digest('hex')
const raw=fs.readFileSync('.eval/data/'+release.file,'utf8')
assert.equal(hash(raw),release.sha256)
const {documents}=JSON.parse(fs.readFileSync('.eval/data/clarify.dialogue.json'))
const pool=raw.trim().split('\n').map(l=>JSON.parse(l)).filter(t=>
  release.conversations[t.conversation_id].partition==='development' &&
  (t.answerability||t.Answerability)[0]==='ANSWERABLE')
// Fixed release positions chosen by reading the questions before inference.
const cases=[19,24,33,37,46,49,2,3,6,7,10,15].map(i=>{
 const t=pool[i]
 const history=[]
 for(let j=0;j<t.input.length-1;j+=2){
   history.push({question:t.input[j].text,answer_excerpt:Array.from(t.input[j+1].text).slice(0,600).join(''),document_id:null})
 }
 const ids=[...new Set(t.contexts.map(p=>hash(p.text.trim())))]
 assert.ok(ids.length&&ids.every(id=>documents[id]))
 return {id:t.task_id,kind:t.Collection,question:t.input.at(-1).text,history:history.slice(-3),
   scope:null,facts:[t.targets[0].text],evidence:ids.map(id=>[id,null]),retry_mode:'agent'}
})
assert.equal(cases.filter(c=>c.history.length).length,6)
fs.writeFileSync('.eval/data/controls.dialogue.json',JSON.stringify({documents,cases}))
