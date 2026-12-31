export type DocumentInfo = { id: string; name: string; chunks: number }
export type Source = DocumentInfo & { chunk: number; text: string }
export type Step =
  | { type: "plan"; queries: string[] }
  | { type: "search"; query: string; added: number }
  | { type: "context"; passage: number; added: number }
  | { type: "verify"; supported: boolean }
  | { type: "revise" }
export type Answer = { answer: string; sources: Source[]; steps?: Step[]; verified?: boolean }

type AgentEvent =
  | { event: "step"; step: Step }
  | { event: "answer"; result: Answer }
  | { event: "error"; error: string }

async function investigate(question: string, id: string, progress: (step: Step) => void, signal: AbortSignal) {
  const response = await fetch("/api/chat/stream", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ question, document_id: id || null, mode: "agent" }),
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
  list: () => request<DocumentInfo[]>("documents"),
  remove: (id: string) => request<void>("documents/" + id, { method: "DELETE" }),
  upload(file: File) {
    const body = new FormData()
    body.append("file", file)
    return request<DocumentInfo>("documents", { method: "POST", body })
  },
  ask(question: string, id: string, signal?: AbortSignal) {
    return request<Answer>("chat", {
      signal,
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ question, document_id: id || null }),
    })
  },
}
