import { afterEach, describe, expect, it, vi } from "vitest";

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

type Listener = (event: { waitUntil: (work: Promise<unknown>) => void }) => void;

const TAB = { id: "open-reader", postMessage: () => {} } as unknown as Client;
const stores = new Map<string, Map<string, Response>>();

function keyOf(key: Request | string): string {
  return typeof key === "string" ? key : key.url;
}

function appCaches(): string[] {
  return [...stores.keys()].filter((name) => name.startsWith("eq-app-"));
}

function installGlobals(body: string): void {
  const open = (name: string) => {
    const store = stores.get(name) ?? new Map<string, Response>();
    stores.set(name, store);
    return Promise.resolve({
      match: (key: Request | string) => Promise.resolve(store.get(keyOf(key))?.clone()),
      put: (key: Request | string, res: Response) => {
        store.set(keyOf(key), res);
        return Promise.resolve();
      },
      keys: () => Promise.resolve([]),
      delete: () => Promise.resolve(true),
    });
  };
  vi.stubGlobal("caches", {
    open,
    keys: () => Promise.resolve([...stores.keys()]),
    delete: (name: string) => Promise.resolve(stores.delete(name)),
  });
  vi.spyOn(globalThis, "fetch").mockImplementation(() => Promise.resolve(new Response(body)));
  Object.assign(self, { clients: { claim: () => Promise.resolve(), matchAll: () => Promise.resolve([TAB]) } });
}

async function runBuild(version: string, entry: string) {
  vi.resetModules();
  vi.doMock("$app/env", () => ({ browser: false, dev: false, building: false, version }));
  vi.doMock("$app/manifest", () => ({ assets: [], immutable: [{ path: `_app/immutable/entry/${entry}` }] }));
  vi.doMock("$app/paths", () => ({ resolve: (id: string) => `/${id}` }));
  installGlobals(entry);
  const listeners = new Map<string, Listener>();
  vi.spyOn(self, "addEventListener").mockImplementation((type: string, listener: unknown) => {
    listeners.set(type, listener as Listener);
  });
  const worker = await import("#src/service-worker.js");
  const run = async (type: string): Promise<void> => {
    let work: Promise<unknown> = Promise.resolve();
    listeners.get(type)?.({
      waitUntil: (next) => {
        work = next;
      },
    });
    await work;
  };
  return { worker, run };
}

afterEach(() => {
  meta.clear();
  stores.clear();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe.each([
  ["the same version", "1.1.0"],
  ["a new version", "1.2.0"],
  ["a timestamp version", "1766600000000"],
])("replacing a 1.1.0 build from %s", (_label, previous) => {
  it("installs beside the running cache and does not prune it while an earlier reader is open", async () => {
    const before = await runBuild(previous, "app.old.js");
    await before.run("install");
    await before.run("activate");
    await before.worker.onAppReady(TAB, previous);
    meta.delete(before.worker.PRUNE_DEADLINE_KEY);
    const [oldName] = appCaches();
    const oldShell = await stores
      .get(oldName ?? "")
      ?.get("/")
      ?.clone()
      .text();

    const after = await runBuild("1.1.0", "app.new.js");
    await after.run("install");

    expect(appCaches()).toHaveLength(2);
    expect(
      await stores
        .get(oldName ?? "")
        ?.get("/")
        ?.clone()
        .text(),
    ).toBe(oldShell);

    await after.run("activate");
    await after.worker.maybeFinalizeHandoff();

    expect(meta.has(after.worker.PRUNE_DEADLINE_KEY)).toBe(false);
  });
});
