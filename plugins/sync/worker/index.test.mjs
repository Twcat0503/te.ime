// node --test plugins/sync/worker: the Worker against a KV namespace kept in memory.
import { test } from "node:test";
import assert from "node:assert/strict";
import worker from "./index.mjs";

const SECRET = "0123456789abcdef0123";

function memoryKv() {
  const map = new Map();
  const counts = { lists: 0, writes: 0 };
  return {
    map,
    counts,
    async get(key, type) {
      if (!map.has(key)) return null;
      const value = map.get(key);
      return type === "arrayBuffer" || typeof value !== "string" ? value : String(value);
    },
    async put(key, value) {
      counts.writes += 1;
      map.set(key, value);
    },
    async list({ prefix }) {
      counts.lists += 1;
      const keys = [...map.keys()].filter((k) => k.startsWith(prefix)).map((name) => ({ name }));
      return { keys, list_complete: true };
    },
  };
}

function call(env, method, path, { secret = SECRET, body } = {}) {
  const headers = secret ? { authorization: `Bearer ${secret}` } : {};
  return worker.fetch(new Request(`https://hub.test${path}`, { method, headers, body }), env);
}

test("keeps items for those with the secret", async () => {
  const env = { HUB: memoryKv(), HUB_SECRET: SECRET };
  assert.equal((await call(env, "GET", "/v1/health", { secret: null })).status, 200);
  assert.equal((await call(env, "GET", "/v1/items", { secret: "wrong-secret-0123456" })).status, 401);
  assert.equal((await call(env, "GET", "/v1/items", { secret: null })).status, 401);
  const sealed = new Uint8Array([0, 255, 34, 92, 10]);
  assert.equal((await call(env, "PUT", "/v1/items/0123456789abcdef.tesync", { body: sealed })).status, 204);
  const got = await call(env, "GET", "/v1/items/0123456789abcdef.tesync");
  assert.equal(got.status, 200);
  assert.deepEqual(new Uint8Array(await got.arrayBuffer()), sealed);
  assert.equal(await (await call(env, "GET", "/v1/items")).text(), "0123456789abcdef.tesync\n");
  assert.equal((await call(env, "GET", "/v1/items/missing.tesync")).status, 404);
  assert.equal((await call(env, "GET", "/v1/items/..%2fx")).status, 404);
  assert.equal((await call(env, "DELETE", "/v1/items/group.txt")).status, 405);
});

test("lists items from its index, which uploads mend", async () => {
  const env = { HUB: memoryKv(), HUB_SECRET: SECRET };
  // A namespace from before the index: listed once, then never again
  env.HUB.map.set("item:aaaaaaaaaaaaaaaa.tesync", new Uint8Array([1]));
  for (let round = 0; round < 5; round++) {
    assert.equal(await (await call(env, "GET", "/v1/items")).text(), "aaaaaaaaaaaaaaaa.tesync\n");
  }
  assert.equal(env.HUB.counts.lists, 1);
  // Uploading again writes only the item
  const writes = env.HUB.counts.writes;
  await call(env, "PUT", "/v1/items/aaaaaaaaaaaaaaaa.tesync", { body: new Uint8Array([2]) });
  assert.equal(env.HUB.counts.writes, writes + 1);
  // A name lost from the index comes back with its device's next upload
  env.HUB.map.set("index", "");
  await call(env, "PUT", "/v1/items/aaaaaaaaaaaaaaaa.tesync", { body: new Uint8Array([3]) });
  assert.equal(await (await call(env, "GET", "/v1/items")).text(), "aaaaaaaaaaaaaaaa.tesync\n");
  assert.equal(env.HUB.counts.lists, 1);
});

test("refuses to run without a real secret", async () => {
  const env = { HUB: memoryKv(), HUB_SECRET: "" };
  assert.equal((await call(env, "GET", "/v1/items", { secret: "" })).status, 401);
});
