import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ActivePack } from "#lib/offline/meta.js";

const { metaMock } = vi.hoisted(() => ({
  metaMock: {
    getActivePack: vi.fn<() => Promise<ActivePack | null>>(),
    setActivePack: vi.fn<(pack: ActivePack) => Promise<void>>(),
    clearActivePack: vi.fn<() => Promise<void>>(),
  },
}));

vi.mock("$app/env", () => ({ browser: true }));
vi.mock("#lib/offline/meta.js", () => metaMock);

import { createOfflineStore } from "#lib/offline/offline-store.svelte.js";

const MIRROR_KEY = "easyquran.offline.pack";

interface FakeCache {
  keys: () => Promise<Request[]>;
  put: (req: Request, res: Response) => Promise<void>;
}

interface CachesApi {
  has(name: string): Promise<boolean>;
  open(name: string): Promise<FakeCache>;
  delete(name: string): Promise<boolean>;
}

function installFakeCaches(): CachesApi & {
  seed(name: string, count: number): void;
  names(): string[];
  throws(hasThrows: boolean): void;
  calls: { has: number; open: number; delete: number };
} {
  const stores = new Map<string, Request[]>();
  const calls = { has: 0, open: 0, delete: 0 };
  let hasThrows = false;
  const api = {
    calls,
    seed(name: string, count: number) {
      stores.set(
        name,
        Array.from({ length: count }, (_, i) => new Request(`https://t/${name}/${i}`)),
      );
    },
    names: () => [...stores.keys()],
    throws(value: boolean) {
      hasThrows = value;
    },
    has: (name: string): Promise<boolean> => {
      calls.has += 1;
      if (hasThrows) return Promise.reject(new Error("caches.has exploded"));
      return Promise.resolve(stores.has(name));
    },
    open: (name: string): Promise<FakeCache> => {
      calls.open += 1;
      let entry = stores.get(name);
      if (!entry) {
        entry = [];
        stores.set(name, entry);
      }
      const snapshot = entry;
      return Promise.resolve({
        keys: () => Promise.resolve([...snapshot]),
        put: (req: Request) => {
          if (!snapshot.some((stored) => stored.url === req.url)) snapshot.push(req);
          return Promise.resolve();
        },
      });
    },
    delete: (name: string): Promise<boolean> => {
      calls.delete += 1;
      return Promise.resolve(stores.delete(name));
    },
  };
  return api;
}

function flushMicrotasks(): Promise<void> {
  return Promise.resolve();
}

async function flushMany(): Promise<void> {
  for (let i = 0; i < 50; i++) await flushMicrotasks();
}

function installFakeLocks(): void {
  let tail: Promise<unknown> = Promise.resolve();
  Object.defineProperty(navigator, "locks", {
    value: {
      request: (_name: string, task: () => Promise<unknown>) => {
        const run = tail.then(task);
        tail = run.catch(() => undefined);
        return run;
      },
    },
    configurable: true,
  });
}

function removeLocks(): void {
  Object.defineProperty(navigator, "locks", { value: null, configurable: true });
}

function sharedRecord(initial: ActivePack): () => ActivePack | null {
  let record: ActivePack | null = initial;
  metaMock.getActivePack.mockImplementation(() => Promise.resolve(record));
  metaMock.setActivePack.mockImplementation((pack) => {
    record = pack;
    return Promise.resolve();
  });
  metaMock.clearActivePack.mockImplementation(() => {
    record = null;
    return Promise.resolve();
  });
  return () => record;
}

const PACK_BODY = JSON.stringify({ version: 1, entries: { "/page/1/__data.json": 0 }, bodies: ["payload"] });
const OLD_PACK: ActivePack = { packId: "old", entries: 1, bytes: 5, savedAt: 1 };

function servePackDeploy(download: (attempt: number) => Promise<Response>): () => number {
  let attempts = 0;
  const manifestBody = JSON.stringify({
    pack: "/offline/pack.new.json",
    bytes: new TextEncoder().encode(PACK_BODY).byteLength,
    entries: 1,
  });
  vi.spyOn(globalThis, "fetch").mockImplementation((url) => {
    if (typeof url === "string" && url.includes("manifest.json")) {
      return Promise.resolve(new Response(manifestBody, { status: 200 }));
    }
    attempts += 1;
    return download(attempts);
  });
  return () => attempts;
}

function gate(): { open: () => void; opened: Promise<void> } {
  let open = (): void => {};
  const opened = new Promise<void>((resolve) => {
    open = resolve;
  });
  return { open, opened };
}

function settle(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 20));
}

function installOldPack(): ReturnType<typeof installFakeCaches> {
  const caches = installFakeCaches();
  caches.seed("eq-pack-old", 1);
  vi.stubGlobal("caches", caches);
  return caches;
}

function installStorageEstimate(): void {
  Object.defineProperty(navigator, "storage", {
    value: { estimate: () => Promise.resolve({ usage: 1000, quota: 5000 }) },
    configurable: true,
  });
}

beforeEach(() => {
  vi.resetModules();
  localStorage.clear();
  metaMock.getActivePack.mockReset();
  metaMock.setActivePack.mockReset();
  metaMock.clearActivePack.mockReset();
  metaMock.getActivePack.mockResolvedValue(null);
  metaMock.setActivePack.mockResolvedValue(undefined);
  metaMock.clearActivePack.mockResolvedValue(undefined);
  installStorageEstimate();
  installFakeLocks();
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("OfflineStore #reconcile", () => {
  it("clears a stale mirror and resets to idle when no active pack record exists", async () => {
    const mirror = { packId: "abc", entries: 3, bytes: 99, savedAt: 1 };
    localStorage.setItem(MIRROR_KEY, JSON.stringify(mirror));
    metaMock.getActivePack.mockResolvedValue(null);
    const caches = installFakeCaches();
    vi.stubGlobal("caches", caches);

    const store = createOfflineStore();
    store.hydrate();
    await flushMany();

    expect(store.status).toBe("idle");
    expect(store.activePack).toBeNull();
    expect(JSON.parse(localStorage.getItem(MIRROR_KEY) ?? "null")).toBeNull();
    expect(caches.calls.has).toBe(0);
    expect(metaMock.clearActivePack).not.toHaveBeenCalled();
  });

  it("treats a missing cache as incomplete and clears both meta and cache", async () => {
    const active: ActivePack = { packId: "abc", entries: 3, bytes: 99, savedAt: 1 };
    metaMock.getActivePack.mockResolvedValue(active);
    const caches = installFakeCaches();
    vi.stubGlobal("caches", caches);
    vi.spyOn(globalThis, "fetch").mockResolvedValue(new Response("not found", { status: 404 }));

    const store = createOfflineStore();
    store.hydrate();
    await flushMany();

    expect(store.status).toBe("idle");
    expect(store.activePack).toBeNull();
    expect(metaMock.clearActivePack).toHaveBeenCalledTimes(1);
    expect(caches.calls.has).toBe(2);
    expect(caches.calls.delete).toBe(1);
  });

  it("marks the store active when the cache exists with the expected entry count", async () => {
    const active: ActivePack = { packId: "abc", entries: 3, bytes: 99, savedAt: 1 };
    metaMock.getActivePack.mockResolvedValue(active);
    const caches = installFakeCaches();
    caches.seed("eq-pack-abc", 3);
    vi.stubGlobal("caches", caches);
    vi.spyOn(globalThis, "fetch").mockResolvedValue(new Response("not found", { status: 404 }));

    const store = createOfflineStore();
    store.hydrate();
    await flushMany();

    expect(store.status).toBe("active");
    expect(store.activePack).toEqual(active);
    expect(metaMock.clearActivePack).not.toHaveBeenCalled();
  });

  it("treats a cache with a mismatched entry count as incomplete", async () => {
    const active: ActivePack = { packId: "abc", entries: 9, bytes: 99, savedAt: 1 };
    metaMock.getActivePack.mockResolvedValue(active);
    const caches = installFakeCaches();
    caches.seed("eq-pack-abc", 2);
    vi.stubGlobal("caches", caches);

    const store = createOfflineStore();
    store.hydrate();
    await flushMany();

    expect(store.status).toBe("idle");
    expect(store.activePack).toBeNull();
    expect(metaMock.clearActivePack).toHaveBeenCalledTimes(1);
    expect(caches.calls.delete).toBe(1);
  });

  it("retries reconcile after 30s when caches.has throws (unknown state)", async () => {
    vi.useFakeTimers();
    const active: ActivePack = { packId: "abc", entries: 3, bytes: 99, savedAt: 1 };
    metaMock.getActivePack.mockResolvedValue(active);
    const caches = installFakeCaches();
    caches.throws(true);
    vi.stubGlobal("caches", caches);

    const store = createOfflineStore();
    store.hydrate();
    await flushMany();

    expect(metaMock.getActivePack).toHaveBeenCalledTimes(1);
    expect(caches.calls.has).toBe(1);

    caches.throws(false);
    caches.seed("eq-pack-abc", 3);
    await vi.advanceTimersByTimeAsync(30_000);
    await flushMany();

    expect(metaMock.getActivePack).toHaveBeenCalledTimes(2);
    expect(caches.calls.has).toBe(2);
    expect(store.status).toBe("active");
  });
});

describe("OfflineStore.enable", () => {
  it("short-circuits to active without fetching the pack when the pack id is unchanged", async () => {
    const active: ActivePack = { packId: "abc", entries: 3, bytes: 50, savedAt: 1 };
    metaMock.getActivePack.mockResolvedValue(active);
    const caches = installFakeCaches();
    caches.seed("eq-pack-abc", 3);
    vi.stubGlobal("caches", caches);
    const manifestBody = JSON.stringify({
      pack: "/offline/pack.abc.json",
      bytes: 50,
      entries: 3,
    });
    const fetchSpy = vi.spyOn(globalThis, "fetch").mockResolvedValue(new Response(manifestBody, { status: 200 }));

    const store = createOfflineStore();
    store.hydrate();
    await flushMany();
    await store.enable();

    expect(store.status).toBe("active");
    const fetchedUrls = fetchSpy.mock.calls.map(([url]) => {
      return typeof url === "string" ? url : "";
    });
    expect(fetchedUrls.some((u) => u.includes("pack.abc.json"))).toBe(false);
  });

  it("reports an error when the streamed pack size does not match the manifest", async () => {
    const manifestBody = JSON.stringify({
      pack: "/offline/pack.new.json",
      bytes: 999,
      entries: 1,
    });
    const packBody = "tiny";
    const fetchSpy = vi.spyOn(globalThis, "fetch").mockImplementation((url) => {
      if (typeof url === "string" && url.includes("manifest.json")) {
        return Promise.resolve(new Response(manifestBody, { status: 200 }));
      }
      const stream = new ReadableStream<Uint8Array>({
        start(controller) {
          controller.enqueue(new TextEncoder().encode(packBody));
          controller.close();
        },
      });
      return Promise.resolve(new Response(stream, { status: 200 }));
    });
    const caches = installFakeCaches();
    vi.stubGlobal("caches", caches);

    const store = createOfflineStore();
    store.hydrate();
    await flushMany();

    await store.enable();

    expect(store.status).toBe("error");
    expect(fetchSpy).toHaveBeenCalled();
  });

  it("revalidates the manifest and leaves the hashed pack on the default cache mode", async () => {
    const manifestBody = JSON.stringify({
      pack: "/offline/pack.new.json",
      bytes: 999,
      entries: 1,
    });
    const fetchSpy = vi.spyOn(globalThis, "fetch").mockImplementation((url) => {
      if (typeof url === "string" && url.includes("manifest.json")) {
        return Promise.resolve(new Response(manifestBody, { status: 200 }));
      }
      return Promise.resolve(new Response("tiny", { status: 200 }));
    });
    vi.stubGlobal("caches", installFakeCaches());

    const store = createOfflineStore();
    store.hydrate();
    await flushMany();
    await store.enable();

    const calls = fetchSpy.mock.calls.map(([url, init]) => ({
      url: typeof url === "string" ? url : "",
      init,
    }));
    const manifestCalls = calls.filter((call) => call.url.endsWith("/offline/manifest.json"));
    expect(manifestCalls.length).toBeGreaterThan(0);
    for (const call of manifestCalls) expect(call.init?.cache).toBe("no-cache");
    const packCall = calls.find((call) => call.url.includes("pack.new.json"));
    expect(packCall).toBeDefined();
    expect(packCall?.init?.cache).toBeUndefined();
  });

  it("reuses bootCheck's manifest when the active pack is outdated", async () => {
    const active: ActivePack = { packId: "old", entries: 1, bytes: 5, savedAt: 1 };
    metaMock.getActivePack.mockResolvedValue(active);
    const caches = installFakeCaches();
    caches.seed("eq-pack-old", 1);
    vi.stubGlobal("caches", caches);
    const packBody = JSON.stringify({
      version: 1,
      entries: { "/page/1/__data.json": 0 },
      bodies: ["payload"],
    });
    const manifestBody = JSON.stringify({
      pack: "/offline/pack.new.json",
      bytes: new TextEncoder().encode(packBody).byteLength,
      entries: 1,
    });
    const fetchSpy = vi.spyOn(globalThis, "fetch").mockImplementation((url) => {
      if (typeof url === "string" && url.includes("manifest.json")) {
        return Promise.resolve(new Response(manifestBody, { status: 200 }));
      }
      return Promise.resolve(new Response(packBody, { status: 200 }));
    });

    const store = createOfflineStore();
    store.hydrate();
    await vi.waitFor(() => {
      expect(metaMock.setActivePack).toHaveBeenCalledTimes(1);
    });

    const fetchedUrls = fetchSpy.mock.calls.map(([url]) => {
      return typeof url === "string" ? url : "";
    });
    expect(fetchedUrls.filter((url) => url.includes("manifest.json"))).toHaveLength(1);
    expect(fetchedUrls.filter((url) => url.includes("pack.new.json"))).toHaveLength(1);
  });
});

describe("OfflineStore across tabs", () => {
  it("downloads an upgrade once, so a second tab cannot fail and remove it", async () => {
    const record = sharedRecord(OLD_PACK);
    const caches = installOldPack();
    const attempts = servePackDeploy((attempt) => {
      return Promise.resolve(new Response(PACK_BODY, { status: attempt === 1 ? 200 : 429 }));
    });

    createOfflineStore().hydrate();
    createOfflineStore().hydrate();
    await settle();

    expect(attempts()).toBe(1);
    expect(record()?.packId).toBe("new");
    expect(caches.names()).toEqual(["eq-pack-new"]);
  });

  it("keeps the previous pack when the new one cannot be recorded", async () => {
    const record = sharedRecord(OLD_PACK);
    metaMock.setActivePack.mockRejectedValue(new Error("quota"));
    const caches = installOldPack();
    servePackDeploy(() => Promise.resolve(new Response(PACK_BODY)));

    const store = createOfflineStore();
    store.hydrate();
    await settle();

    expect(record()?.packId).toBe("old");
    expect(caches.names()).toEqual(["eq-pack-old"]);
    expect(store.status).toBe("active");
  });

  it("leaves no pack when another tab disables during an upgrade", async () => {
    const record = sharedRecord(OLD_PACK);
    const caches = installOldPack();
    const download = gate();
    servePackDeploy(async () => {
      await download.opened;
      return new Response(PACK_BODY);
    });

    createOfflineStore().hydrate();
    await settle();
    const other = createOfflineStore();
    const disabled = other.disable();
    download.open();
    await disabled;

    expect(record()).toBeNull();
    expect(caches.names()).toEqual([]);
    expect(other.status).toBe("idle");
  });

  it("never deletes the committed pack after a failed download without Web Locks", async () => {
    removeLocks();
    const record = sharedRecord(OLD_PACK);
    const caches = installOldPack();
    const failure = gate();
    servePackDeploy(async (attempt) => {
      if (attempt === 1) return new Response(PACK_BODY);
      await failure.opened;
      return new Response("limit", { status: 429 });
    });

    createOfflineStore().hydrate();
    createOfflineStore().hydrate();
    await settle();
    failure.open();
    await settle();

    expect(record()?.packId).toBe("new");
    expect(caches.names()).toEqual(["eq-pack-new"]);
  });

  it("does not clear or delete an incomplete pack without Web Locks", async () => {
    removeLocks();
    sharedRecord({ ...OLD_PACK, entries: 9 });
    const caches = installOldPack();

    const store = createOfflineStore();
    store.hydrate();
    await settle();

    expect(store.status).toBe("idle");
    expect(metaMock.clearActivePack).not.toHaveBeenCalled();
    expect(caches.names()).toEqual(["eq-pack-old"]);
  });
});
