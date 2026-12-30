export type DocumentInfo = { id: string; name: string; chunks: number }
export type Source = DocumentInfo & { chunk: number; text: string }
export type Answer = { answer: string; sources: Source[] }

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
  list: () => request<DocumentInfo[]>("documents"),
  remove: (id: string) => request<void>("documents/" + id, { method: "DELETE" }),
  upload(file: File) {
    const body = new FormData()
    body.append("file", file)
    return request<DocumentInfo>("documents", { method: "POST", body })
  },
  ask(question: string, id: string) {
    return request<Answer>("chat", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ question, document_id: id || null }),
    })
  },
}
