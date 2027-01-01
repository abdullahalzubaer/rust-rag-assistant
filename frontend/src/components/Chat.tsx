import { useEffect, useRef, useState } from "react"
import { ChevronDown, FileText, LoaderCircle, Search, ListChecks, BookOpen, RotateCcw, ShieldCheck, CircleAlert } from "lucide-react"
import { loadPdf } from "../pdfStore"
import type { DocumentInfo, Turn, Step } from "../api"

export type Conversation = { id: string; scope: string; contextStart: number; turns: Turn[] }

function Activity({ steps, verified }: { steps: Step[]; verified?: boolean }) {
  const pending = verified === undefined
  const count = steps.filter(s => s.type === "search").length
  const heading = pending
    ? (!steps.length ? "Planning searches…" : steps.at(-1)?.type === "revise" ? "Revising the answer…" : "Reviewing evidence…")
    : verified ? "Question and citations checked" : steps.at(-1)?.type === "clarify" ? "Clarification needed" : "Insufficient evidence"
  const Status = pending ? LoaderCircle : verified ? ShieldCheck : CircleAlert
  return <details className="activity" open={pending}>
    <summary>
      <Status size={16} className={pending ? "animate-spin" : ""} />
      {heading}
      {count > 0 && <span>{count} {count === 1 ? "search" : "searches"}</span>}
      <ChevronDown size={15} />
    </summary>
    <ol>
      {steps.map((step, i) => {
        switch (step.type) {
          case "plan": return <li key={i}><ListChecks size={15} />Planned {step.queries.length} {step.queries.length === 1 ? "query" : "queries"}</li>
          case "search":
          case "context": return <li key={i}>
            {step.type === "search"
              ? <><Search size={15} /><span>{step.query}</span></>
              : <><BookOpen size={15} /><span>Read around passage {step.passage}</span></>}
            <small>{step.added || "No"} new {step.added === 1 ? "passage" : "passages"}</small>
          </li>
          case "revise": return <li key={i}><RotateCcw size={15} />Requested a revised answer</li>
          case "clarify": return <li key={i}><CircleAlert size={15} />The question needs a more specific subject</li>
          case "verify": return <li key={i}>{step.supported ? <ShieldCheck size={15} /> : <CircleAlert size={15} />}
            {step.supported ? "The draft answered the question with cited evidence" : "The draft failed the question or citation check"}</li>
        }
      })}
    </ol>
  </details>
}

function PdfLinks({ id, pages: [first, last] }: { id: string; pages: [number, number] }) {
  const [url, setUrl] = useState<string>()
  useEffect(() => {
    let active = true
    let link: string | undefined
    loadPdf(id).then(pdf => {
      if (!active) return
      if (pdf) link = URL.createObjectURL(pdf)
      setUrl(link ?? "")
    }).catch(() => { if (active) setUrl("") })
    return () => {
      active = false
      if (link) URL.revokeObjectURL(link)
    }
  }, [id])
  return <div className="flex flex-wrap gap-4 px-3 pb-3">
    {url === "" && "Original PDF unavailable in this browser."}
    {url && (first === last ? [first] : [first, last]).map(page =>
      <a key={page} className="text-accent underline" target="_blank" rel="noopener noreferrer"
        href={url + "#page=" + page}>Open PDF at page {page} ↗</a>)}
  </div>
}

export function Chat({ docs, turns, pending, progress }: { docs: DocumentInfo[]; turns: Turn[]; pending: string; progress?: Step[] }) {
  const [expanded, setExpanded] = useState<Set<string>>(new Set())
  const end = useRef<HTMLDivElement>(null)
  useEffect(() => { end.current?.scrollIntoView({ block: "end" }) }, [turns, pending, progress])

  return <section className="thread" aria-label="Conversation" aria-live="polite">
    <div className="content">
      {turns.map(({ question, answer, sources, retrieved, steps, verified, repeated, resolved_question, selected_mode }, i) => <article key={i}>
        <p className="question">{question}</p>
        <div className="flex items-center gap-2 font-semibold mb-3">
          <img width="21" src="/folio.svg" alt="" /> Folio
          {selected_mode && !repeated && <small className="font-normal opacity-75">Auto · {selected_mode === "quick" ? "Quick" : "Agent"}</small>}
        </div>
        {repeated ? <small>Repeated from this chat · No new search</small> : resolved_question && <p className="text-sm opacity-75 mb-2">Searched for “{resolved_question}”</p>}
        {!repeated && steps && <Activity steps={steps} verified={verified} />}
        <p className="whitespace-pre-wrap">{answer}</p>
        {(sources.length > 0 || retrieved?.length) ? <div className="mt-4">
          <h3 className="text-sm mb-2 font-medium">{sources.length ? "Sources" : "Search results · Unverified"}</h3>
          {(sources.length ? sources : retrieved ?? []).map((s, j) => <details className="source" key={s.id + ":" + j}
            onToggle={event => {
              const open = event.currentTarget.open
              const key = [i, j, s.id].join(":")
              setExpanded(old => {
                const next = new Set(old)
                if (open) next.add(key)
                else next.delete(key)
                return next
              })
            }}>
            <summary>
              {sources.length > 0 && <span className="text-accent">[{j + 1}]</span>}<FileText size={16} />
              <span className="truncate">{s.name}</span>
              <span className="ml-auto whitespace-nowrap">{s.pages ? (s.pages[0] === s.pages[1] ? "Page " + s.pages[0] : "Pages " + s.pages.join("–")) : "Chunk " + s.chunk}</span><ChevronDown size={16} />
            </summary>
            {!s.pages && /\.pdf$/i.test(s.name) && <div className="px-3 pb-3 text-accent">
              This PDF was indexed without page numbers. Upload the original again and ask in a new chat with the new copy selected to see page links.
            </div>}
            {s.pages && expanded.has([i, j, s.id].join(":")) && docs.some(d => d.id === s.id) &&
              <PdfLinks id={s.id} pages={s.pages} />}
            <p className="whitespace-pre-wrap">{s.text}</p>
          </details>)}
        </div> : null}
      </article>)}
      {pending && <><p className="question">{pending}</p>
        {progress ? <Activity steps={progress} /> :
          <div className="flex items-center gap-2 text-sm"><LoaderCircle className="animate-spin" size={16} />Searching your documents…</div>}
      </>}
      <div ref={end} className="h-6" />
    </div>
  </section>
}
