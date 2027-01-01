import { test } from "node:test"
import assert from "node:assert/strict"
import { api } from "../src/api.ts"

test("read the active model IDs and report failed lookups", async t => {
  const models = { chat: "publisher/Dialog", embedding: "Vector" }
  const fetchModels = t.mock.method(globalThis, "fetch", async url => {
    assert.equal(url, "/api/models")
    return Response.json(models)
  })
  assert.deepEqual(await api.models(), models)
  fetchModels.mock.mockImplementation(async () => Response.json({ error: "Lookup failed" }, { status: 502 }))
  await assert.rejects(api.models(), /Lookup failed/)
})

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

test("repeat the answer locally with its sources and keep the original topic", async () => {
  const { localRepeat, recentHistory } = await import("../src/api.ts")
  const turn = { question: "RQ2?", answer: "A".repeat(599)+"🌊more", sources: [{ text: "private" }] }
  const repeat = localRepeat("say it again?", [turn])
  assert.equal(repeat.answer, turn.answer)
  assert.deepEqual(repeat.sources, turn.sources)
  assert.equal(localRepeat("say it again in German", [turn]), undefined)
  assert.throws(() => localRepeat("repeat that", []))
  const history = recentHistory([turn, repeat], "doc")
  assert.equal(history.length, 1)
  assert.equal(history[0].answer_excerpt, "A".repeat(599)+"🌊")
  assert.equal(history[0].document_id, "doc")
  assert.ok(!JSON.stringify(history).includes("private"))
})

test("send the last three turns including a pending clarification", async t => {
  const { recentHistory } = await import("../src/api.ts")
  const turns = ["a","b","c","Which services?"].map(question => ({
    question, answer: "Which department?", sources: [], steps: [{ type: "clarify" }]
  }))
  const history = recentHistory(turns, "")
  assert.deepEqual(history.map(h => h.question), ["b","c","Which services?"])
  assert.equal(history.at(-1).clarification_requested, true)
  assert.equal(history.at(-1).answer_excerpt, "Which department?")
  t.mock.method(globalThis, "fetch", async (_, init) => {
    assert.deepEqual(JSON.parse(init.body).history, history)
    return Response.json({ answer: "done", sources: [] })
  })
  await api.ask("Procurement", "", undefined, history)
})

test("replay conversational variants and preserve citations for an older reply", async () => {
  const { localRepeat, displayReply } = await import("../src/api.ts")
  const first = { question: "Who?", answer: "Mira", sources: [{ chunk: 1 }] }
  const turns = [first, { question: "Where?", answer: "Berlin", sources: [] }]
  for (const phrase of ["say it again", "What did you just say?", "Could you repeat that?", "say   it again!"]) {
    assert.equal(localRepeat(phrase, turns).answer, "Berlin")
  }
  assert.equal(localRepeat("Say it more simply", turns), undefined)
  const older = displayReply("Go back one response", turns, { repeat: 2 })
  assert.equal(older.question, "Go back one response")
  assert.deepEqual(older.sources, first.sources)
  assert.equal(older.answer, first.answer)
})

test("Auto delegates the resolved mode choice to the server", async t => {
  t.mock.method(globalThis, "fetch", async (_, init) => {
    assert.equal(JSON.parse(init.body).mode, "auto")
    return Response.json({ selected_mode: "quick", answer: "Example", sources: [] })
  })
  const reply = await api.ask("Who wrote this?", "", undefined, [], true)
  assert.equal(reply.selected_mode, "quick")
})
