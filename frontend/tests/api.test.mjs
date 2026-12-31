import { test } from "node:test"
import assert from "node:assert/strict"
import { api } from "../src/api.ts"

test("upload one file as multipart and let the browser supply its boundary", async t => {
  const file = new File(["water"], "survey.txt")
  t.mock.method(globalThis, "fetch", async (url, init) => {
    assert.equal(url, "/api/documents")
    assert.equal(init.method, "POST")
    assert.equal(init.body.get("file").name, file.name)
    assert.equal(init.headers, undefined)
    return Response.json({ id: "1", name: file.name, chunks: 1 })
  })
  assert.equal((await api.upload(file)).name, file.name)
})

test("scope a question to a single file or the whole library", async t => {
  const seen = []
  t.mock.method(globalThis, "fetch", async (url, init) => {
    assert.equal(url, "/api/chat")
    seen.push(JSON.parse(init.body))
    return Response.json({ answer: "At the pier.", sources: [] })
  })
  await api.ask("Where?", "doc")
  await api.ask("When?", "")
  assert.deepEqual(seen, [
    { question: "Where?", document_id: "doc" },
    { question: "When?", document_id: null },
  ])
})

test("accept empty DELETE responses and report service errors", async t => {
  t.mock.method(globalThis, "fetch", async (url, init) => {
    if (init?.method === "DELETE") {
      assert.equal(url, "/api/documents/abc")
      return new Response(null, { status: 204 })
    }
    return Response.json({ error: "Cannot list documents." }, { status: 502 })
  })
  await api.remove("abc")
  await assert.rejects(api.list(), /Cannot list documents/)
})

test("handle a reverse proxy failure without exposing the HTML error page", async t => {
  t.mock.method(globalThis, "fetch", async () => new Response("<html>", { status: 502 }))
  await assert.rejects(api.list(), /backend connection/)
})

test("agent reports progress across fragmented UTF-8 lines and preserves scope", async t => {
  const events = []
  const step = { type: "plan", queries: ["München"] }
  const result = { answer: "Mira", sources: [], verified: true, steps: [step] }
  const stream = [{ event: "step", step }, { event: "answer", result }].map(e => JSON.stringify(e)).join("\n")
  const bytes = new TextEncoder().encode(stream)
  t.mock.method(globalThis, "fetch", async (url, init) => {
    assert.equal(url, "/api/chat/stream")
    assert.deepEqual(JSON.parse(init.body), { question: "Who?", document_id: "abc", mode: "agent" })
    return new Response(new ReadableStream({
      start(controller) {
        for (const byte of bytes) controller.enqueue(new Uint8Array([byte]))
        controller.close()
      },
    }))
  })
  const answer = await api.investigate("Who?", "abc", e => events.push(e), new AbortController().signal)
  assert.deepEqual(events, [step])
  assert.deepEqual(answer, result)
})

test("agent surfaces rejected and interrupted streams", async t => {
  for (const [body, message] of [
    ['{"event":"error","error":"Model unavailable"}\n', /Model unavailable/],
    ['{"event":"step","step":{"type":"revise"}}\n', /disconnected/],
  ]) {
    const mock = t.mock.method(globalThis, "fetch", async () => new Response(body))
    await assert.rejects(api.investigate("Who?", "", () => {}, new AbortController().signal), message)
    mock.mock.restore()
  }
})

test("stopping an agent request aborts the underlying fetch", async t => {
  const controller = new AbortController()
  t.mock.method(globalThis, "fetch", async (_, init) => {
    assert.equal(init.signal, controller.signal)
    return new Promise((_, reject) => {
      init.signal.addEventListener("abort", () => reject(init.signal.reason))
    })
  })
  const pending = api.investigate("Who?", "", () => {}, controller.signal)
  controller.abort()
  await assert.rejects(pending, { name: "AbortError" })
})
