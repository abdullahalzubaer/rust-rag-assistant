import { useEffect, useRef } from "react"
import { ChevronDown, FileText, LoaderCircle, Search, ListChecks, BookOpen, RotateCcw, ShieldCheck, CircleAlert } from "lucide-react"
import type { Answer, Step } from "../api"

export type Turn = Answer & { question: string }
export type Conversation = { id: string; turns: Turn[] }

function Activity({ steps, verified }: { steps: Step[]; verified?: boolean }) {
  const pending = verified === undefined
  const count = steps.filter(s => s.type === "search").length
  const heading = pending
    ? (!steps.length ? "Planning searches…" : steps.at(-1)?.type === "revise" ? "Revising the answer…" : "Reviewing evidence…")
    : verified ? "Citations checked" : "Insufficient evidence"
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
          case "verify": return <li key={i}>{step.supported ? <ShieldCheck size={15} /> : <CircleAlert size={15} />}
            {step.supported ? "The model found support in the cited passages" : "The draft failed the citation check"}</li>
        }
      })}
    </ol>
  </details>
}

export function Chat({ turns, pending, progress }: { turns: Turn[]; pending: string; progress?: Step[] }) {
  const end = useRef<HTMLDivElement>(null)
  useEffect(() => { end.current?.scrollIntoView({ block: "end" }) }, [turns, pending, progress])

  return <section className="thread" aria-label="Conversation" aria-live="polite">
    <div className="content">
      {turns.map(({ question, answer, sources, steps, verified }, i) => <article key={i}>
        <p className="question">{question}</p>
        <div className="flex items-center gap-2 font-semibold mb-3">
          <img width="21" src="/folio.svg" alt="" /> Folio
        </div>
        {steps && <Activity steps={steps} verified={verified} />}
        <p className="whitespace-pre-wrap">{answer}</p>
        {sources.length > 0 && <div className="mt-4">
          <h3 className="text-sm mb-2 font-medium">Sources</h3>
          {sources.map((s, j) => <details className="source" key={j}>
            <summary>
              <span className="text-accent">[{j + 1}]</span><FileText size={16} />
              <span className="truncate">{s.name}</span>
              <span className="ml-auto whitespace-nowrap">Chunk {s.chunk}</span><ChevronDown size={16} />
            </summary>
            <p className="whitespace-pre-wrap">{s.text}</p>
          </details>)}
        </div>}
      </article>)}
      {pending && <><p className="question">{pending}</p>
        {progress ? <Activity steps={progress} /> :
          <div className="flex items-center gap-2 text-sm"><LoaderCircle className="animate-spin" size={16} />Searching your documents…</div>}
      </>}
      <div ref={end} className="h-6" />
    </div>
  </section>
}
