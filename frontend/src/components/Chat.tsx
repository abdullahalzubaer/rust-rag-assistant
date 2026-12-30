import { useEffect, useRef } from "react"
import { ChevronDown, FileText, LoaderCircle } from "lucide-react"
import type { Answer } from "../api"

export type Turn = Answer & { question: string }
export type Conversation = { id: string; turns: Turn[] }

export function Chat({ turns, pending }: { turns: Turn[]; pending: string }) {
  const end = useRef<HTMLDivElement>(null)
  useEffect(() => { end.current?.scrollIntoView({ block: "end" }) }, [turns, pending])

  return <section className="thread" aria-label="Conversation" aria-live="polite">
    <div className="content">
      {turns.map(({ question, answer, sources }, i) => <article key={i}>
        <p className="question">{question}</p>
        <div className="flex items-center gap-2 font-semibold mb-3">
          <img width="21" src="/folio.svg" alt="" /> Folio
        </div>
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
        <div className="flex items-center gap-2 text-sm"><LoaderCircle className="animate-spin" size={16} />Searching your documents…</div>
      </>}
      <div ref={end} className="h-6" />
    </div>
  </section>
}
