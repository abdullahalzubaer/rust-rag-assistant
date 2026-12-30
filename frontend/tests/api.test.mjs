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
