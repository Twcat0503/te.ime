// A te-sync hub on Cloudflare Workers (docs/adr/0028-sync-plugin.md): the same API as
// `te-sync hub serve`, items kept in a KV namespace bound as HUB, the secret set as HUB_SECRET.
// It only ever sees what devices encrypted.

const MAX_BODY = 16 * 1024 * 1024;
const MAX_ITEMS = 256;
const PREFIX = "item:";
// The item names, one per line. KV allows far fewer lists than reads a day on the free plan,
// and every device lists the items each round.
const INDEX = "index";
const NAME = /^[a-z0-9][a-z0-9.-]{0,63}$/;

function validName(name) {
  return NAME.test(name) && !name.includes("..");
}

// Every byte is compared whatever the first difference.
function sameSecret(given, secret) {
  const a = new TextEncoder().encode(given);
  const b = new TextEncoder().encode(secret);
  if (a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i++) diff |= a[i] ^ b[i];
  return diff === 0;
}

function reply(status, body = null) {
  return new Response(body, {
    status,
    headers: { "content-type": "application/octet-stream" },
  });
}

function tidy(list) {
  return [...new Set(list.filter(validName))].sort();
}

async function names(kv) {
  const index = await kv.get(INDEX);
  if (index !== null) return tidy(index.split("\n"));
  // Only for a namespace without an index yet.
  const found = [];
  let cursor;
  do {
    const page = await kv.list({ prefix: PREFIX, cursor });
    for (const key of page.keys) found.push(key.name.slice(PREFIX.length));
    cursor = page.list_complete ? undefined : page.cursor;
  } while (cursor);
  const list = tidy(found);
  await kv.put(INDEX, list.join("\n"));
  return list;
}

export default {
  async fetch(request, env) {
    const path = new URL(request.url).pathname;
    if (path === "/v1/health") return reply(200, "ok\n");
    const auth = request.headers.get("authorization") ?? "";
    if (!env.HUB_SECRET || env.HUB_SECRET.length < 16 || !auth.startsWith("Bearer ")
        || !sameSecret(auth.slice(7).trim(), env.HUB_SECRET)) {
      return reply(401);
    }
    if (path === "/v1/items") {
      if (request.method !== "GET") return reply(405);
      const list = await names(env.HUB);
      return reply(200, list.map((name) => name + "\n").join("") || "\n");
    }
    const name = path.startsWith("/v1/items/") ? path.slice("/v1/items/".length) : "";
    if (!validName(name)) return reply(404);
    if (request.method === "GET") {
      const value = await env.HUB.get(PREFIX + name, "arrayBuffer");
      return value === null ? reply(404) : reply(200, value);
    }
    if (request.method === "PUT") {
      const declared = Number(request.headers.get("content-length") ?? "0");
      if (declared > MAX_BODY) return reply(413);
      const body = await request.arrayBuffer();
      if (body.byteLength > MAX_BODY) return reply(413);
      // A name missing from the index, a new one or one lost to two devices writing the index at
      // once, is added back by the next upload of its device.
      const list = await names(env.HUB);
      const known = list.includes(name);
      if (!known && list.length >= MAX_ITEMS) return reply(507);
      await env.HUB.put(PREFIX + name, body);
      if (!known) await env.HUB.put(INDEX, tidy([...list, name]).join("\n"));
      return reply(204);
    }
    return reply(405);
  },
};
