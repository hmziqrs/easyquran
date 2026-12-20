import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("$app/env", () => ({
  browser: false,
  dev: false,
  building: false,
  version: "test-v1",
}));

vi.mock("$app/manifest", () => ({
  assets: [
    { path: "robots.txt" },
    { path: ".DS_Store" },
    { path: "quran-meta/translations.json" },
    { path: "quran-meta/quran-data.json" },
  ],
  immutable: [{ path: "favicon.png" }],
  prerendered: [],
  routes: [],
}));

vi.mock("$app/paths", () => ({
  resolve: (id: string) => `/${id}`,
  asset: (id: string) => `/${id}`,
  match: () => Promise.resolve(null),
}));

const { memIdb } = vi.hoisted(() => ({ memIdb: new Map<string, Map<string, unknown>>() }));

vi.mock("../../../lib/workers/idb", () => ({
  IDB_VERSION: 1,
  openIdb: (db: string, store: string) => Promise.resolve({ db, store }),
  idbGet: (h: { db: string; store: string }, _store: string, key: unknown) =>
    Promise.resolve(memIdb.get(`${h.db} ${h.store}`)?.get(key as string)),
  idbPut: (h: { db: string; store: string }, _store: string, value: unknown, key?: unknown) => {
    const k = `${h.db} ${h.store}`;
    let map = memIdb.get(k);
    if (!map) {
      map = new Map();
      memIdb.set(k, map);
    }
    if (key !== undefined) map.set(key as string, value);
    return Promise.resolve();
  },
  idbDelete: (h: { db: string; store: string }, _store: string, key: unknown) => {
    memIdb.get(`${h.db} ${h.store}`)?.delete(key as string);
    return Promise.resolve();
  },
  idbScan: (h: { db: string; store: string }, _store: string, prefix: string) => {
    const out: Record<string, unknown> = {};
    const storeMap = memIdb.get(`${h.db} ${h.store}`);
    if (storeMap) {
      for (const [k, v] of storeMap) {
        if (k.startsWith(prefix)) out[k.slice(prefix.length)] = v;
      }
    }
    return Promise.resolve(out);
  },
}));

vi.mock("#lib/config/site.js", () => ({ QURAN: { apiBase: "" } }));
vi.mock("#lib/data/quran.js", () => ({ translationIdFromSegments: () => "en.test" }));
vi.mock("#lib/server/quran-data.js", () => ({ QURAN_DATA: {} }));

await import("../../../service-worker");

class FakeCache {
  readonly entries = new Map<string, Response>();
  puts = 0;

  match(req: Request | string): Promise<Response | undefined> {
    const key = req instanceof Request ? new URL(req.url).pathname : req;
    return Promise.resolve(this.entries.get(key));
  }
  put(req: Request | string, res: Response): Promise<void> {
    this.puts++;
    const key = req instanceof Request ? new URL(req.url).pathname : req;
    this.entries.set(key, res);
    return Promise.resolve();
  }
  delete(req: Request | string): Promise<boolean> {
    void req;
    return Promise.resolve(false);
  }
  keys(): Promise<Request[]> {
    return Promise.resolve([...this.entries.keys()].map((k) => new Request(`https://easyquran.fyi${k}`)));
  }
}

class FakeCacheStorage {
  readonly caches = new Map<string, FakeCache>();
  open(name: string): Promise<FakeCache> {
    let c = this.caches.get(name);
    if (!c) {
      c = new FakeCache();
      this.caches.set(name, c);
    }
    return Promise.resolve(c);
  }
  has(name: string): Promise<boolean> {
    return Promise.resolve(this.caches.has(name));
  }
  delete(name: string): Promise<boolean> {
    return Promise.resolve(this.caches.delete(name));
  }
  keys(): Promise<string[]> {
    return Promise.resolve([...this.caches.keys()]);
  }
}

class FakeFetchEvent extends Event {
  readonly request: Request;
  respondWithCalled = false;
  response: unknown = undefined;

  constructor(request: Request) {
    super("fetch");
    this.request = request;
  }
  respondWith(r: unknown): void {
    this.respondWithCalled = true;
    this.response = r;
  }
}

class FakeInstallEvent extends Event {
  promise: Promise<void> | undefined;

  constructor() {
    super("install");
  }
  waitUntil(p: unknown): void {
    this.promise = p as Promise<void>;
  }
}

class FakePrivatePushEvent extends Event {
  readonly data = {
    json: vi.fn(() => ({
      notification: { title: "Private account title", body: "Private payment details" },
      data: { url: "/private/payment", user_id: "7", token: "private-token" },
    })),
  };
  promise: Promise<void> | undefined;
  constructor() {
    super("push");
  }
  waitUntil(promise: Promise<void>): void {
    this.promise = promise;
  }
}

const ORIGIN = self.location.origin;

function makeRequest(pathname: string, init?: RequestInit): Request {
  return new Request(`${ORIGIN}${pathname}`, init);
}

function dispatchFetch(req: Request): FakeFetchEvent {
  const ev = new FakeFetchEvent(req);
  self.dispatchEvent(ev);
  return ev;
}

async function flush(): Promise<void> {
  for (let i = 0; i < 12; i++) await Promise.resolve();
  await new Promise<void>((r) => setTimeout(r, 10));
}

let fakeCaches: FakeCacheStorage;

function totalPuts(): number {
  let n = 0;
  for (const c of fakeCaches.caches.values()) n += c.puts;
  return n;
}

beforeEach(() => {
  memIdb.clear();
  fakeCaches = new FakeCacheStorage();
  vi.stubGlobal("caches", fakeCaches);
  vi.stubGlobal(
    "BroadcastChannel",
    class {
      postMessage(): void {}
      close(): void {}
      addEventListener(): void {}
      removeEventListener(): void {}
    },
  );
  vi.stubGlobal("fetch", vi.fn().mockResolvedValue(new Response("api body")));
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("background push privacy", () => {
  it("replaces legacy private payload with a generic authenticated-account link", async () => {
    const showNotification = vi
      .fn<(title: string, options: NotificationOptions) => Promise<void>>()
      .mockResolvedValue(undefined);
    vi.stubGlobal("registration", { showNotification });
    const event = new FakePrivatePushEvent();
    self.dispatchEvent(event);
    await event.promise;
    expect(event.data.json).not.toHaveBeenCalled();
    expect(showNotification).toHaveBeenCalledWith("EasyQuran", {
      body: "Open EasyQuran to view notifications.",
      icon: "/icons/icon-192.png",
      badge: "/icons/badge-96.png",
      tag: "easyquran-notifications",
      data: { url: "/account" },
    });
  });
});

describe("W5 same-origin /api/ requests never enter Cache Storage", () => {
  it("does not call respondWith for a same-origin /api/ GET (bypass)", () => {
    const ev = dispatchFetch(makeRequest("/api/quran/sources/en.sahih/range?from=1&to=7"));
    expect(ev.respondWithCalled).toBe(false);
  });

  it("leaves every Cache Storage bucket empty after an /api/ GET", async () => {
    dispatchFetch(makeRequest("/api/quran/sources/en.sahih/range?from=1&to=7"));
    await flush();
    expect(totalPuts()).toBe(0);
    for (const name of fakeCaches.caches.keys()) {
      expect(name.startsWith("eq-app-") || name === "eq-pages-v1" || name === "eq-data-v1").toBe(true);
      const cache = fakeCaches.caches.get(name);
      expect(cache ? (await cache.keys()).length : 0).toBe(0);
    }
  });

  it.each([
    "/api/quran/search?q=mercy",
    "/api/quran/sources/en.sahih/surah/1",
    "/api/auth/session",
    "/api/quran/v1/surah/1",
  ])("bypasses %s regardless of path depth", (pathname) => {
    const ev = dispatchFetch(makeRequest(pathname));
    expect(ev.respondWithCalled).toBe(false);
  });

  it("still handles a non-/api/ same-origin GET through respondWith (control)", () => {
    const ev = dispatchFetch(makeRequest("/some-app-route"));
    expect(ev.respondWithCalled).toBe(true);
  });

  it("ignores non-GET /api/ requests at the top of the handler (method guard)", () => {
    const ev = dispatchFetch(makeRequest("/api/quran/search", { method: "POST" }));
    expect(ev.respondWithCalled).toBe(false);
  });
});

describe("kit 3 manifest entries normalize to leading-slash, filtered precache", () => {
  it("precache() installs manifest entries under slash-prefixed keys and drops excluded files", async () => {
    const ev = new FakeInstallEvent();
    self.dispatchEvent(ev);
    await ev.promise;
    const app = fakeCaches.caches.get("eq-app-test-v1");
    expect(app).toBeDefined();
    const keys = [...(app?.entries.keys() ?? [])];
    expect(keys).toContain("/favicon.png");
    expect(keys).not.toContain("favicon.png");
    expect(keys).toContain("/");
    expect(keys).toContain("/surah");
    expect(keys).not.toContain("/robots.txt");
    expect(keys).not.toContain("/.DS_Store");
    expect(keys).not.toContain("/quran-meta/translations.json");
    expect(keys).toContain("/quran-meta/quran-data.json");
  });

  it("serves a precached manifest asset cache-first with no background revalidate", async () => {
    const app = await fakeCaches.open("eq-app-test-v1");
    await app.put("/favicon.png", new Response("cached-favicon"));
    const ev = dispatchFetch(makeRequest("/favicon.png"));
    expect(ev.respondWithCalled).toBe(true);
    const res = (await ev.response) as Response;
    expect(await res.text()).toBe("cached-favicon");
    await flush();
    expect(vi.mocked(fetch)).not.toHaveBeenCalled();
  });
});
