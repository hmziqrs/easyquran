import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("$app/env", () => ({ browser: false, dev: false, building: false, version: "test-v1" }));
vi.mock("$app/manifest", () => ({ assets: [], immutable: [], prerendered: [], routes: [] }));
vi.mock("$app/paths", () => ({ resolve: (id: string) => `/${id}`, asset: (id: string) => `/${id}` }));

const { meta } = vi.hoisted(() => ({ meta: new Map<string, unknown>() }));

vi.mock("#lib/workers/idb.js", () => ({
  openIdb: () => Promise.resolve({}),
  idbGet: (_db: unknown, _store: string, key: string) => Promise.resolve(meta.get(key)),
  idbPut: (_db: unknown, _store: string, value: unknown, key: string) => {
    meta.set(key, value);
    return Promise.resolve();
  },
  idbDelete: (_db: unknown, _store: string, key: string) => {
    meta.delete(key);
    return Promise.resolve();
  },
  idbScan: (_db: unknown, _store: string, prefix: string) => {
    const matches = [...meta].filter(([key]) => key.startsWith(prefix));
    return Promise.resolve(Object.fromEntries(matches.map(([key, value]) => [key.slice(prefix.length), value])));
  },
}));

import { PRUNE_DEADLINE_KEY, cacheFirstApp, onAppReady } from "#src/service-worker.js";

const CHUNK = "https://easyquran.fyi/_app/immutable/chunks/dock.old.js";
const TAB = { id: "tab" } as Client;

function installCaches(older: Map<string, Response>): void {
  const stores = new Map([["eq-app-previous", older]]);
  const open = (name: string) => {
    const store = stores.get(name) ?? new Map<string, Response>();
    stores.set(name, store);
    return Promise.resolve({
      match: (key: Request | string) => Promise.resolve(store.get(typeof key === "string" ? key : key.url)?.clone()),
      put: () => Promise.resolve(),
      keys: () => Promise.resolve([]),
      delete: () => Promise.resolve(true),
    });
  };
  vi.stubGlobal("caches", { open, keys: () => Promise.resolve([...stores.keys()]) });
}

beforeEach(() => {
  meta.clear();
  (self as unknown as { clients: unknown }).clients = { matchAll: () => Promise.resolve([TAB]) };
});

describe("a tab left on the previous build", () => {
  it("gets its own chunk from the older cache once the server has dropped it", async () => {
    installCaches(new Map([[CHUNK, new Response("old chunk")]]));
    vi.spyOn(globalThis, "fetch").mockResolvedValue(new Response("gone", { status: 404 }));

    const res = await cacheFirstApp(new Request(CHUNK));

    expect(await res.text()).toBe("old chunk");
  });

  it("keeps the server's failure when no cache has the chunk", async () => {
    installCaches(new Map());
    vi.spyOn(globalThis, "fetch").mockResolvedValue(new Response("gone", { status: 404 }));

    expect((await cacheFirstApp(new Request(CHUNK))).status).toBe(404);
  });

  it("does not count as ready, whether it sends its old version or none", async () => {
    installCaches(new Map());

    await onAppReady(TAB, "test-v0");
    await onAppReady(TAB, undefined);
    expect(meta.has(PRUNE_DEADLINE_KEY)).toBe(false);

    await onAppReady(TAB, "test-v1");
    expect(meta.has(PRUNE_DEADLINE_KEY)).toBe(true);
  });
});
