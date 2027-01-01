export type DocumentInfo = { id: string; name: string; chunks: number }
export type ActiveModels = { chat: string; embedding: string; reranker?: string }
export type Source = DocumentInfo & { chunk: number; text: string; pages?: [number, number] }
export type Step =
  | { type: "plan"; queries: string[] }
  | { type: "search"; query: string; added: number }
  | { type: "context"; passage: number; added: number }
  | { type: "verify"; supported: boolean }
  | { type: "clarify" }
  | { type: "revise" }
export type Answer = { selected_mode?: "quick" | "agent"; repeated?: boolean; resolved_question?: string; answer: string; sources: Source[]; retrieved?: Source[]; steps?: Step[]; verified?: boolean }

export type Turn = Answer & { question: string }

function recentTurns(turns: Turn[]) {
  return turns.filter(t => !t.repeated).slice(-3)
}

export function recentHistory(turns: Turn[], scope: string) {
  return recentTurns(turns).map(t => ({
    document_id: scope || null,
    question: t.resolved_question || t.question,
    answer_excerpt: t.sources.length || t.steps?.at(-1)?.type === "clarify" ? Array.from(t.answer).slice(0, 600).join("") : "",
    clarification_requested: t.steps?.at(-1)?.type === "clarify",
  }))
}

export function localRepeat(question: string, turns: Turn[]): Turn | undefined {
  question = question.normalize("NFKC").replace(/\s+/g, " ").trim()
  if (/^(?:what did you (?:just |last )?say|(?:could|can|would) you (?:please )?(?:repeat (?:that|it)|say (?:that|it) again)|come again|once more|again)[.!?]*$/i.test(question)) return replay(turns, 1)
  if (!/^(?:please )?(?:say (?:it|that) again|repeat(?: that| it| (?:your |the )?(?:last |previous )?(?:answer|response))?)(?: please)?[.!?]*$/i.test(question)) return
  return replay(turns, 1)
}

export function replay(turns: Turn[], index: number): Turn {
  const previous = recentTurns(turns).at(-index)
  if (!previous) throw Error("There’s no earlier answer in this chat to repeat.")
  return { ...previous, repeated: true }
}

type History = ReturnType<typeof recentHistory>

type Reply = Answer | { repeat: number }

export function displayReply(question: string, turns: Turn[], reply: Reply): Turn {
  const answer = "repeat" in reply ? replay(turns, reply.repeat) : reply
  return { ...answer, question }
}

type AgentEvent =
  | { event: "step"; step: Step }
  | { event: "answer"; result: Reply }
  | { event: "error"; error: string }

async function investigate(question: string, id: string, progress: (step: Step) => void, signal: AbortSignal, history: History = []) {
  const response = await fetch("/api/chat/stream", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ history: history.length ? history : undefined, question, document_id: id || null, mode: "agent" }),
    signal,
  })
  if (!response.ok || !response.body) {
    const data = await response.json().catch(() => null)
    throw new Error(data?.error || "Cannot reach the agent. Check the backend connection.")
  }
  // Both JSON lines and individual UTF-8 characters may cross network chunks.
  const reader = response.body.pipeThrough(new TextDecoderStream()).getReader()
  let buffer = ""
  try {
    while (true) {
      const { done, value } = await reader.read()
      const lines = (buffer + (value ?? "")).split("\n")
      buffer = done ? "" : lines.pop()!
      for (const line of lines) {
        if (!line.trim()) continue
        const event: AgentEvent = JSON.parse(line)
        if (event.event === "error") throw new Error(event.error)
        if (event.event === "answer") return event.result
        if (event.event === "step") progress(event.step)
      }
      if (done) throw new Error("The agent disconnected before returning an answer.")
    }
  } finally {
    await reader.cancel().catch(() => {})
  }
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch("/api/" + path, init)
  if (response.status === 204) return undefined as T
  const data = await response.json().catch(() => null)
  if (!response.ok || !data) {
    throw new Error(data?.error || "Cannot reach Folio. Check the backend connection.")
  }
  return data
}

export const api = {
  investigate,
  models: (signal?: AbortSignal) => request<ActiveModels>("models", { signal }),
  list: () => request<DocumentInfo[]>("documents"),
  remove: (id: string) => request<void>("documents/" + id, { method: "DELETE" }),
  upload(file: File) {
    const body = new FormData()
    body.append("file", file)
    return request<DocumentInfo>("documents", { method: "POST", body })
  },
  ask(question: string, id: string, signal?: AbortSignal, history: History = [], auto = false) {
    return request<Reply>("chat", {
      signal,
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ mode: auto ? "auto" : undefined, history: history.length ? history : undefined, question, document_id: id || null }),
    })
  },
}
