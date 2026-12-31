import { useEffect, useRef, useState } from "react"
import {
  AlignLeft, ArrowUp, Check, ChevronDown, ChevronRight, CircleHelp, Cpu, FileText,
  Layers, Lightbulb, ListChecks, LoaderCircle, MessageSquare, Moon, PanelLeft,
  Paperclip, Plus, Sun, Trash2, UploadCloud, X, Square, Workflow, Zap,
} from "lucide-react"
import { api, type DocumentInfo, type Step } from "./api"
import { Button } from "./components/ui/button"
import { Textarea } from "./components/ui/textarea"
import { Book } from "./components/Book"
import { Chat, type Conversation } from "./components/Chat"
import { Modal } from "./components/Modal"

const prompts = [
  { icon: AlignLeft, title: "Summarize", text: "Summarize the main points in my documents." },
  { icon: Lightbulb, title: "Key insights", text: "What are the most important insights in my documents?" },
  { icon: ListChecks, title: "Action items", text: "List the action items and any deadlines mentioned in my documents." },
]
const narrow = () => window.matchMedia("(max-width: 760px)").matches
const errorText = (err: unknown) => err instanceof Error ? err.message : "Something went wrong. Please retry."

export default function App() {
  const [sidebar, setSidebar] = useState(!narrow())
  const [dark, setDark] = useState(localStorage.getItem("theme") === "dark")
  const [modal, setModal] = useState<"help" | "provider" | DocumentInfo | null>(null)
  const [docs, setDocs] = useState<DocumentInfo[]>([])
  const [scope, setScope] = useState("")
  const [chats, setChats] = useState<Conversation[]>([])
  const [active, setActive] = useState("")
  const [draft, setDraft] = useState("")
  const [pending, setPending] = useState("")
  const [agent, setAgent] = useState(true)
  const [steps, setSteps] = useState<Step[]>([])
  const controller = useRef<AbortController | null>(null)
  const [uploading, setUploading] = useState("")
  const [error, setError] = useState("")
  const [offline, setOffline] = useState(false)
  const [dragging, setDragging] = useState(false)
  const file = useRef<HTMLInputElement>(null)
  const editor = useRef<HTMLTextAreaElement>(null)
  const chat = chats.find(c => c.id === active)
  const selected = docs.find(d => d.id === scope)
  const busy = Boolean(pending || uploading)
  const landing = !chat && !pending

  async function refresh() {
    try {
      setDocs(await api.list())
      setOffline(false)
    } catch { setOffline(true) }
  }
  useEffect(() => { void refresh() }, [])
  useEffect(() => {
    const screen = window.matchMedia("(max-width: 760px)")
    const resize = () => setSidebar(!screen.matches)
    screen.addEventListener("change", resize)
    return () => screen.removeEventListener("change", resize)
  }, [])
  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k" && !modal) {
        e.preventDefault()
        if (!busy) switchChat("")
      }
      if (e.key === "Escape" && narrow() && !modal) setSidebar(false)
    }
    window.addEventListener("keydown", handler)
    return () => window.removeEventListener("keydown", handler)
  }, [busy, modal])
  useEffect(() => {
    const node = editor.current
    if (!node) return
    node.style.height = "auto"
    node.style.height = Math.min(140, node.scrollHeight) + "px"
  }, [draft])

  function switchChat(id: string) {
    setActive(id)
    setDraft("")
    setError("")
    if (narrow()) setSidebar(false)
    editor.current?.focus()
  }

  async function upload(files: FileList | null) {
    if (!files?.length || busy) return
    const queue = Array.from(files)
    const failures = []
    setError("")
    if (narrow()) setSidebar(false)
    for (const item of queue) {
      setUploading(item.name)
      try {
        if (!/\.(pdf|txt)$/i.test(item.name)) throw Error("Select a PDF or TXT file.")
        if (item.size > 10 * 1024 * 1024) throw Error("File exceeds 10 MiB.")
        const doc = await api.upload(item)
        setDocs(old => [...old, doc])
        setScope("")
      } catch (e) { failures.push(item.name + " — " + errorText(e)) }
    }
    setUploading("")
    setError(failures.join(" "))
    if (offline) void refresh()
    editor.current?.focus()
  }

  async function removeDocument(doc: DocumentInfo) {
    setModal(null)
    try {
      await api.remove(doc.id)
      setDocs(old => old.filter(d => d.id !== doc.id))
      if (scope === doc.id) setScope("")
    } catch (e) { setError(errorText(e)) }
  }

  async function ask() {
    const question = draft.trim()
    if (!question || busy || controller.current) return
    if (!docs.length) {
      setError("Upload a PDF or TXT file to ask your question.")
      file.current?.click()
      return
    }
    const run = new AbortController()
    controller.current = run
    setSteps([])
    setPending(question)
    setError("")
    setDraft("")
    try {
      const result = agent
        ? await api.investigate(question, scope, step => setSteps(old => [...old, step]), run.signal)
        : await api.ask(question, scope, run.signal)
      run.signal.throwIfAborted()
      const id = active || crypto.randomUUID()
      const turns = [...(chat?.turns || []), { question, ...result }]
      setChats(old => [{ id, turns }, ...old.filter(c => c.id !== id)])
      setActive(id)
    } catch (e) {
      if (!run.signal.aborted) setError(errorText(e))
      setDraft(question)
    } finally {
      controller.current = null
      setPending("")
    }
  }

  return <div className={dark ? "app dark" : "app"}
    onDragOver={e => { e.preventDefault(); if (!busy) setDragging(true) }}
    onDragLeave={e => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDragging(false) }}
    onDrop={e => { e.preventDefault(); setDragging(false); void upload(e.dataTransfer.files) }}>
    <input ref={file} type="file" accept=".pdf,.txt" multiple hidden onChange={e => {
      void upload(e.target.files)
      e.target.value = ""
    }} />
    {dragging && <div className="drop-overlay">Drop PDF or TXT files here</div>}
    {sidebar && <>
      <button className="scrim" aria-label="Close document panel" onClick={() => setSidebar(false)} />
      <aside>
        <div className="brand">
          <img width="33" src="/folio.svg" alt="" />Folio
          <Button size="icon" variant="ghost" className="ml-auto" aria-label="Collapse sidebar" onClick={() => setSidebar(false)}>
            <PanelLeft size={18} />
          </Button>
        </div>
        <Button className="new" disabled={busy} onClick={() => switchChat("")}>
          <Plus size={18} />New chat <kbd>Ctrl K</kbd>
        </Button>
        <div className="library">
          <h2>Documents <span>{docs.length}</span></h2>
          <button type="button" className="drop" disabled={busy} onClick={() => file.current?.click()}>
            <UploadCloud size={23} />
            <strong>Upload documents</strong>
            <small>PDF or TXT · Up to 10 MB</small>
          </button>
          {offline && <button className="retry" onClick={refresh}>Library unavailable · Retry</button>}
          {docs.map(doc => <div className="row" data-active={doc.id === scope} key={doc.id}>
            <button disabled={busy} title={doc.name + " · " + doc.chunks + " chunks"} onClick={() => {
              setScope(doc.id === scope ? "" : doc.id)
              if (narrow()) setSidebar(false)
            }}><FileText size={16} /><span className="truncate">{doc.name}</span>
              {doc.id === scope && <Check size={14} />}</button>
            <button disabled={busy} aria-label={"Remove " + doc.name} onClick={() => setModal(doc)}><Trash2 size={15}/></button>
          </div>)}
          <h2 className="recent">Recent chats</h2>
          {!chats.length && <p className="empty">No chats yet</p>}
          {chats.map(c => <div className="row" key={c.id} data-active={active === c.id}>
            <button disabled={busy} onClick={() => switchChat(c.id)}><MessageSquare size={16} />
              <span className="truncate">{c.turns[0].question}</span></button>
            <button disabled={busy} aria-label="Clear chat" onClick={() => {
              setChats(chats.filter(old => old.id !== c.id))
              if (active === c.id) switchChat("")
            }}><X size={15} /></button>
          </div>)}
        </div>
        <button className="provider" onClick={() => setModal("provider")}>
          <span><Cpu size={20} /></span>
          <div>NHR@FAU<small>Model provider</small></div>
          <ChevronRight className="ml-auto" size={16} />
        </button>
      </aside>
    </>}
    <main>
      <header>
        {!sidebar && <Button variant="ghost" size="icon" aria-label="Open sidebar" onClick={() => setSidebar(true)}><PanelLeft size={19} /></Button>}
        <MessageSquare className="chat-icon" size={17} />
        <span className="truncate">{chat?.turns[0].question || pending || "New chat"}</span>
        <Button variant="ghost" size="sm" className="help ml-auto" aria-label="How it works" onClick={() => setModal("help")}>
          <CircleHelp size={17} /><span>How it works</span>
        </Button>
        <Button variant="ghost" size="icon" aria-label="Toggle theme" onClick={() => {
          localStorage.setItem("theme", dark ? "light" : "dark")
          setDark(!dark)
        }}>{dark ? <Sun size={18} /> : <Moon size={18} />}</Button>
      </header>
      <div className={landing ? "workspace landing" : "workspace"}>
        {!landing && <Chat turns={chat?.turns || []} pending={pending} progress={agent ? steps : undefined} />}
        <div className="content composer-area">
          {landing && <div className="welcome">
            <Book />
            <h1>Chat with your documents</h1>
            <p>Ask questions and get answers with sources you can check.</p>
          </div>}
          {error && <div className="notice" role="alert">{error}
            <button onClick={() => setError("")} aria-label="Dismiss error"><X size={16} /></button>
          </div>}
          {uploading && <div className="notice" role="status"><LoaderCircle size={16} className="animate-spin" />Indexing {uploading}…</div>}
          <form onSubmit={e => { e.preventDefault(); void ask() }}>
            <Textarea ref={editor} aria-label="Question" rows={2} readOnly={!!pending}
              placeholder={pending ? "Working on your question…" : "Ask a question about your documents…"}
              maxLength={2000} value={draft} onChange={e => setDraft(e.target.value)}
              onKeyDown={e => {
                if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
                  e.preventDefault()
                  void ask()
                }
              }} />
            <div className="tools">
              <Button variant="ghost" size="icon" disabled={busy} aria-label="Attach documents" title="Attach documents" onClick={() => file.current?.click()}><Paperclip size={19} /></Button>
              <label>
                <Layers size={17} /><span className="truncate">{selected?.name || "All documents"}</span><ChevronDown size={14} />
                <select disabled={busy} aria-label="Search scope" value={scope} onChange={e => setScope(e.target.value)}>
                  <option value="">All documents</option>
                  {docs.map(d => <option key={d.id} value={d.id}>{d.name}</option>)}
                </select>
              </label>
              <div role="group" aria-label="Answer mode" className="mode">
                <button type="button" aria-pressed={!agent} disabled={busy} onClick={() => setAgent(false)}
                  title="One search and a direct answer"><Zap size={14} />Quick</button>
                <button type="button" aria-pressed={agent} disabled={busy} onClick={() => setAgent(true)}
                  title="Plan searches, follow leads and check citations"><Workflow size={14} />Agent</button>
              </div>
              {pending
                ? <Button key="stop" type="button" className="send" variant="accent" size="icon" aria-label="Stop answer"
                    onClick={e => { e.preventDefault(); controller.current?.abort() }}><Square size={15} fill="currentColor" /></Button>
                : <Button key="send" type="submit" className="send" variant="accent" disabled={busy} aria-label="Send question" size="icon">
                    <ArrowUp size={21} />
                  </Button>}
            </div>
          </form>
          {landing && <div className="prompts">
            {prompts.map(({ icon: Icon, title, text }) =>
              <Button key={title} size="sm" variant="outline" onClick={() => {
                setDraft(text)
                editor.current?.focus()
              }}><Icon size={16} />{title}</Button>)}
          </div>}
        </div>
      </div>
      <footer>Folio can make mistakes. Check the cited sources.</footer>
    </main>
    {modal && <Modal title={modal === "help" ? "How it works" : modal === "provider" ? "Model provider" : "Remove document?"} close={() => setModal(null)}>
      {modal === "help" ? <>
        <p><b>1. Upload documents</b>Drop a text-based PDF or UTF-8 TXT file anywhere in Folio. Each file can be up to 10 MB.</p>
        <p><b>2. Choose a search mode</b>Agent plans searches, follows leads, and checks its draft against the citations. Quick makes a single search for up to five passages. Both respect your document selection. Each question starts a new search.</p>
        <p><b>3. Check the sources</b>Expand a citation to read its original passage. Chats last until you reload this page. Documents remain indexed until removed.</p>
      </> : modal === "provider" ? <>
        <p><b>NHR@FAU</b>Folio sends document text for embedding, then sends each question and matching passages to the FAU inference service. Only upload material you’re allowed to share.</p>
        <p>Agent mode also sends focused search queries and draft answers to FAU for review. Qdrant stores text chunks and embeddings. All users of this server share the same library.</p>
        <a href="https://hpc.fau.de/request-llm-api-key/" target="_blank" rel="noreferrer">FAU service documentation ↗</a>
      </> : <>
        <p>Remove “{modal.name}” and its {modal.chunks} indexed chunks? Excerpts in existing chats will stay visible until you clear them.</p>
        <div className="flex justify-end gap-2">
          <Button variant="outline" onClick={() => setModal(null)}>Cancel</Button>
          <Button variant="accent" onClick={() => removeDocument(modal)}>Remove</Button>
        </div>
      </>}
    </Modal>}
  </div>
}
