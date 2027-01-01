// Build a reproducible, development-only reference-history comparison.
import fs from 'node:fs'
import {createHash} from 'node:crypto'
import assert from 'node:assert/strict'
const dir='.eval/data/'
const read=p=>fs.readFileSync(p,'utf8')
const hash=s=>createHash('sha256').update(s).digest('hex')
const test=process.argv[2]==='--test'
const splitPath='.eval/conversation-split.json'
const files=['.eval/runs','.eval/baselines','docs'].flatMap(d=>fs.readdirSync(d,{recursive:true}).filter(f=>/\.(jsonl|log|tsv|md)$/.test(f)).map(f=>d+'/'+f))
const prior=new Map()
for(const path of files){
  for(const [id] of read(path).matchAll(/[a-f0-9]{32}<::>\d+/g)){
    if(!prior.has(id)) prior.set(id,new Set())
    prior.get(id).add(path)
  }
}
const data={}
const audit={}
for(const name of ['mtrag','mtragun']){
  const file=fs.readdirSync(dir).find(f=>f.startsWith(name+'-')&&f.endsWith('.jsonl'))
  const raw=read(dir+file)
  const rows=raw.trim().split('\n').map(line=>JSON.parse(line))
  const groups=Object.groupBy(rows,r=>r.conversation_id)
  if(name==='mtrag'){
    const browser=rows.filter(t=>t.input.length===3&&t.contexts.length).slice(1,3)
    for(const t of browser)prior.set(t.task_id,new Set(['browser-history-check',...prior.get(t.task_id)||[]]))
  }
  data[name]=groups
  audit[name]={file,sha256:hash(raw),conversations:{}}
  for(const [id,turns] of Object.entries(groups)){
    assert.ok(turns.every(r=>r.task_id.startsWith(id+'<::>')))
    const attempts=turns.filter(r=>prior.has(r.task_id)).map(r=>[r.task_id,[...prior.get(r.task_id)].sort()])
    const partition=attempts.length||parseInt(hash('folio-dialogue-v1/'+id).slice(0,8),16)%5===0?'development':'test'
    audit[name].conversations[id]={partition,attempts,ids:turns.map(r=>r.task_id)}
  }
}
const label=t=>(t.answerability||t.Answerability)[0]
const eligible=t=>['ANSWERABLE','UNANSWERABLE'].includes(label(t))&&Boolean(t.contexts.length)===(label(t)==='ANSWERABLE')&&t.input.length===2*Number(t.turn)-1&&t.input.every((m,i)=>m.speaker===(i%2?'agent':'user')&&m.text.trim())
for(const [name,release] of Object.entries(audit)){
  const rows=Object.values(release.conversations)
  const pool=Object.keys(data[name]).filter(id=>{
    const group=data[name][id]
    return release.conversations[id].partition==='development'&&group.every(eligible)&&
      (name==='mtrag'?group.every((t,i)=>Number(t.turn)===i+1)&&group.length>=3:group[0].input.length>1&&label(group[0])==='ANSWERABLE')
  }).sort((a,b)=>data[name][a][0].input.length-data[name][b][0].input.length||data[name][a].length-data[name][b].length||hash(a).localeCompare(hash(b)))
  release.sample=pool.slice(0,name==='mtrag'?1:2)
  assert.equal(release.sample.length,name==='mtrag'?1:2)
  console.log(name,{seen:rows.filter(r=>r.attempts.length).length,development:rows.filter(r=>r.partition==='development').length,test:rows.filter(r=>r.partition==='test').length,sample:release.sample})
}
if(test) assert.ok(fs.existsSync(splitPath))
if(fs.existsSync(splitPath))assert.deepEqual(JSON.parse(read(splitPath)),audit,'Exposure changed. Preserve the frozen split and review the new logs.')
else fs.writeFileSync(splitPath,JSON.stringify(audit,null,2),{flag:'wx'})
const documents={},cases=[],names=new Map()
for(const [name,release] of Object.entries(audit)){
  const selected=test?Object.keys(release.conversations).filter(id=>release.conversations[id].partition==="test"):release.sample
  for(const id of selected){
    for(const t of data[name][id]){
      if(!eligible(t))continue
      const evidence=[]
      for(const p of t.contexts){
        const body=p.text.trim()
        if(!names.has(body))names.set(body,name+'/'+hash(body))
        const key=names.get(body)
        documents[key]=body
        if(!evidence.some(([k])=>k===key))evidence.push([key,null])
      }
      const history=[]
      for(let i=0;i<t.input.length-1;i+=2){
        history.push({question:t.input[i].text,answer_excerpt:Array.from(t.input[i+1].text).slice(0,600).join(''),document_id:null})
      }
      const c={id:name+'/'+t.task_id,kind:t.Collection,question:t.input.at(-1).text,scope:null,facts:evidence.length?[t.targets[0].text]:[],evidence}
      cases.push({...c,id:c.id+'/off'})
      if(history.length)cases.push({...c,id:c.id+'/on',history:history.slice(-3)})
    }
  }
}
fs.writeFileSync(dir+(test?'test':'pilot')+'.dialogue.json',JSON.stringify({documents,cases}))
console.log(cases.length,'pairs',Object.keys(documents).length,'passages',cases.filter(c=>c.history).length,"follow-ups")
