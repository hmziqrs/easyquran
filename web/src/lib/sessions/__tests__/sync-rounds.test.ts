import { beforeEach, describe, expect, it, vi } from "vitest";

import type { AuthRequestResult, UnsafeRequestInit } from "#lib/auth/auth-client.js";
import type { JsonRecord } from "#lib/storage/decoders.js";
import { isUuidV7 } from "#lib/sync/ids.js";
import type { RegisteredSyncDomain } from "#lib/sync/index.js";
import { SyncPausedError, SyncRetryAfterError } from "#lib/sync/index.js";

import { noteLeaving } from "#lib/sessions/entry.js";
import { decodeThread } from "#lib/sessions/schema.js";
import type { ReaderTarget, SessionsEngineLike } from "#lib/sessions/store.svelte.js";
import { SessionsStore } from "#lib/sessions/store.svelte.js";

vi.mock("$app/env", () => ({ browser: true }));
vi.mock("$app/env/public", () => ({
  PUBLIC_API_BASE_URL: "https://eq.test/api",
  PUBLIC_QURAN_API_BASE: undefined,
  PUBLIC_ENV: undefined,
  PUBLIC_FCM_VAPID_KEY: undefined,
}));

type Row = JsonRecord;

interface FakeAuth {
  authenticated: boolean;
  user: { id: number } | null;
}

interface FakeResponse {
  readonly status?: number;
  readonly retryAfter?: number;
  readonly body?: Row;
  readonly during?: () => void;
}

function roundBody(over: Row = {}) {
  return {
    serverTime: Date.now(),
    syncEpoch: "1",
    results: [],
    sessions: [],
    progress: [],
    rev: 0,
    latestRev: 0,
    more: false,
    tombstoneFloor: 0,
    ...over,
  };
}

function harness(userId = 7, archive: Row[] = [], engine: Partial<SessionsEngineLike> = {}) {
  const bodies: Row[] = [];
  const answers: Array<FakeResponse | "throw"> = [];
  const respond = (body: Row): AuthRequestResult<never> => {
    const next = answers.shift();
    if (next === "throw") throw new Error("connection lost");
    next?.during?.();
    const status = next?.status ?? 200;
    const mutations: Row[] = Array.isArray(body.mutations) ? plain(body.mutations) : [];
    const results: Row[] = plain(
      mutations.map((m) => ({
        id: m.kind === "progress.upsert" ? `progress:${JSON.stringify(m.surah)}` : m.id,
        status: "applied",
        stamps: {
          identity: m.identityStamp ?? null,
          cursor: m.cursorStamp ?? null,
          lifecycle: m.lifecycleStamp ?? null,
        },
      })),
    );
    const data = next?.body ?? roundBody({ results, rev: 1, latestRev: 1 });
    const result: AuthRequestResult<never> = {
      ok: status < 400,
      status,
      data: (status < 400 ? data : null) as never,
      error: null,
      rotated: false,
    };
    return next?.retryAfter === undefined ? result : { ...result, retryAfter: next.retryAfter };
  };
  const registered: RegisteredSyncDomain[] = [];
  const auth = { authenticated: true, user: { id: userId } };
  const store = new SessionsStore({
    engine: { flush: () => Promise.resolve(undefined), start: () => () => undefined, ...engine },
    auth: {
      unsafeRequest: <T>(_path: string, init: UnsafeRequestInit) => {
        const body = init.body as Row;
        bodies.push(body);
        return Promise.resolve<AuthRequestResult<T>>(respond(body));
      },
      get: <T>(): Promise<{ ok: boolean; data?: T | null }> => {
        const page = archive.shift();
        return Promise.resolve(page === undefined ? { ok: false } : { ok: true, data: page as T });
      },
    },
    state: auth,
    register: (domain) => registered.push(domain),
    unregister: () => undefined,
  });
  store.onAuthTransition();
  const round = () => {
    const domain = registered.at(-1);
    if (domain?.round === undefined) return Promise.reject(new Error("no row domain"));
    return domain.round();
  };
  return { store, bodies, answers, round, auth };
}

function plain<T>(value: unknown): T {
  const parsed: T = JSON.parse(JSON.stringify(value));
  return parsed;
}

function signedOut(): FakeAuth {
  return { authenticated: false, user: null };
}

const surah = (num: number): ReaderTarget => ({
  scope: `surah:${num}`,
  surah: num,
  ayah: 1,
  exact: false,
  sourceId: null,
});

function read(store: SessionsStore, num: number, ayah: number): string {
  const { thread } = store.enter(surah(num));
  store.cursor(num, ayah, null);
  return thread.id;
}

function storedRow(id: string, owner = "7"): Row | undefined {
  const raw = JSON.parse(localStorage.getItem(`easyquran.sessions.${owner}`) ?? "{}") as {
    threads?: Row[];
  };
  return (raw.threads ?? []).find((t) => t.id === id);
}

beforeEach(() => {
  localStorage.clear();
  sessionStorage.clear();
  noteLeaving(false);
});

describe("the row is the queue", () => {
  it("sends dirty rows with stamps, and an ack clears them", async () => {
    const { store, bodies, round } = harness();
    const id = read(store, 2, 30);
    expect(store.dirtyRows().length).toBeGreaterThan(0);
    await round();
    const sent = bodies[0]?.mutations as Row[];
    expect(sent.find((m) => m.id === id)).toMatchObject({
      kind: "session.upsert",
      surah: 2,
      ayah: 30,
      cursorStamp: expect.any(String),
      identityStamp: expect.any(String),
      lifecycleStamp: expect.any(String),
    });
    expect(sent.some((m) => m.kind === "progress.upsert" && m.surah === 2)).toBe(true);
    expect(bodies[0]).toMatchObject({ expectedUserId: 7, client: { protocol: 1, platform: "web" } });
    expect(store.dirtyRows()).toEqual([]);
  });

  it("many offline scrolls are one dirty row", () => {
    const { store } = harness();
    const id = read(store, 2, 2);
    for (let ayah = 3; ayah < 200; ayah += 1) store.cursor(2, ayah, null);
    const threads = store.dirtyRows().filter((r) => r.kind === "session.upsert");
    expect(threads).toHaveLength(1);
    expect(threads[0]).toMatchObject({ id, ayah: 199 });
  });

  it("an edit during the request stays dirty", async () => {
    const { store, answers, round, bodies } = harness();
    const id = read(store, 2, 10);
    answers.push({ during: () => store.cursor(2, 11, null) });
    await round();
    expect(bodies).toHaveLength(1);
    const row = store.dirtyRows().find((r) => r.kind === "session.upsert");
    expect(row).toMatchObject({ id, ayah: 11 });
  });

  it("a kill at any step loses nothing: a dirty row is on disk before any request", () => {
    const first = harness();
    const id = read(first.store, 2, 10);
    first.store.dismiss(id);
    expect(storedRow(id)).toMatchObject({ state: "ended", dirty: true });

    const second = harness();
    expect(second.store.dirtyRows().some((r) => r.kind === "session.upsert" && r.id === id)).toBe(true);
  });

  it("a lost response keeps rows dirty, and the replay is harmless", async () => {
    const { store, answers, round, bodies } = harness();
    const id = read(store, 2, 10);
    answers.push("throw");
    await expect(round()).rejects.toThrow("connection lost");
    expect(store.dirtyRows().some((r) => r.kind === "session.upsert" && r.id === id)).toBe(true);
    await round();
    expect(bodies).toHaveLength(2);
    expect(store.dirtyRows()).toEqual([]);
  });

  it("session expiry keeps dirty rows for that account", async () => {
    const { store, answers, round } = harness();
    const id = read(store, 2, 10);
    answers.push({ status: 401 });
    await expect(round()).rejects.toBeInstanceOf(SyncPausedError);
    store.dismiss(id);
    expect(storedRow(id)).toMatchObject({ dirty: true });
    const again = harness();
    expect(again.store.dirtyRows().length).toBeGreaterThan(0);
  });

  it("a full local store never reports rows as synced", () => {
    const { store } = harness();
    vi.stubGlobal("localStorage", {
      getItem: () => null,
      setItem: () => {
        throw new DOMException("full", "QuotaExceededError");
      },
      removeItem: () => undefined,
    });
    try {
      const id = read(store, 2, 10);
      store.dismiss(id);
      expect(store.storageFailed).toBe(true);
      expect(store.dirtyRows().some((r) => r.kind === "session.upsert" && r.id === id)).toBe(true);
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("a dirty row survives the local cap", () => {
    const { store } = harness();
    const ids: string[] = [];
    for (let i = 1; i <= 80; i += 1) {
      const id = read(store, (i % 100) + 1, 2);
      store.dismiss(id);
      ids.push(id);
    }
    const sent = store.dirtyRows();
    expect(sent.filter((r) => r.kind === "session.upsert")).toHaveLength(80);
  });
});

describe("per-row results", () => {
  it("rejected keeps the row, stops resending, and an edit revives it", async () => {
    const { store, answers, round } = harness();
    const id = read(store, 2, 10);
    answers.push({ body: roundBody({ results: [{ id, status: "rejected", reason: "bad" }] }) });
    await round();
    expect(store.rejectedCount).toBe(1);
    expect(store.dirtyRows().some((r) => r.kind === "session.upsert")).toBe(false);
    store.cursor(2, 11, null);
    expect(store.dirtyRows().some((r) => r.kind === "session.upsert")).toBe(true);
  });

  it("capped stays dirty, is surfaced, and retries", async () => {
    const { store, answers, round } = harness();
    const id = read(store, 2, 10);
    answers.push({ body: roundBody({ results: [{ id, status: "capped" }] }) });
    await round();
    expect(store.cappedCount).toBe(1);
    expect(store.dirtyRows().some((r) => r.kind === "session.upsert" && r.id === id)).toBe(true);
    await round();
    expect(store.cappedCount).toBe(0);
  });

  it("adopts a stamp the server rewrote", async () => {
    const { store, answers, round } = harness();
    const id = read(store, 2, 10);
    const lower = `${Date.now() - 5000}-0000-dev`;
    answers.push({
      body: roundBody({
        results: [{ id, status: "applied", stamps: { identity: lower, cursor: lower, lifecycle: lower } }],
      }),
    });
    await round();
    expect(store.open[0]?.cursorStamp).toBe(lower);
    expect(store.dirtyRows().filter((r) => r.kind === "session.upsert")).toEqual([]);
  });

  it("maps every failure status", async () => {
    const { answers, round, store } = harness();
    answers.push({ status: 403 });
    await expect(round()).rejects.toBeInstanceOf(SyncPausedError);
    answers.push({ status: 429, retryAfter: 90 });
    await expect(round()).rejects.toMatchObject({ seconds: 90 });
    answers.push({ status: 429 });
    await expect(round()).rejects.toBeInstanceOf(SyncRetryAfterError);
    answers.push({ status: 503 });
    await expect(round()).rejects.toThrow("503");
    answers.push({ status: 404 });
    await expect(round()).rejects.toThrow("404");
    answers.push({ status: 426 });
    await expect(round()).rejects.toBeInstanceOf(SyncPausedError);
    expect(store.updateRequired).toBe(true);
  });
});

describe("delta pull", () => {
  const remote = (id: string, over: Row = {}) => ({
    id,
    origin: "index",
    originRef: null,
    scope: "surah:9",
    boundEnd: null,
    surah: 9,
    ayah: 4,
    localPage: null,
    ratio: null,
    sourceId: null,
    device: "phone",
    deviceId: "other",
    startedAt: "2026-11-01T00:00:00.000Z",
    updatedAt: "2026-11-01T00:00:00.000Z",
    endedAt: null,
    endReason: null,
    state: "open",
    identityStamp: `${Date.now() - 1000}-0000-other`,
    cursorStamp: `${Date.now() - 1000}-0000-other`,
    lifecycleStamp: `${Date.now() - 1000}-0000-other`,
    rev: 5,
    ...over,
  });
  const RID = "019a0000-0000-7000-8000-000000000009";

  it("an empty response deletes nothing", async () => {
    const { store, round } = harness();
    read(store, 2, 10);
    await round();
    expect(store.open).toHaveLength(1);
    await round();
    expect(store.open).toHaveLength(1);
  });

  it("deletes only on a tombstone, and saves since after the page lands", async () => {
    const { store, answers, round, bodies } = harness();
    answers.push({ body: roundBody({ sessions: [remote(RID)], rev: 5, latestRev: 5 }) });
    await round();
    expect(store.open.map((t) => t.id)).toEqual([RID]);
    answers.push({
      body: roundBody({
        sessions: [
          {
            id: RID,
            state: "deleted",
            rev: 6,
            identityStamp: "1",
            cursorStamp: "1",
            lifecycleStamp: `${Date.now()}-0000-other`,
          },
        ],
        rev: 6,
        latestRev: 6,
      }),
    });
    await round();
    expect(store.open).toEqual([]);
    await round();
    expect(bodies.at(-1)).toMatchObject({ since: 6 });
  });

  it("a page that never landed is pulled again from the same place", async () => {
    const { answers, round, bodies } = harness();
    answers.push({ body: roundBody({ rev: 100, latestRev: 500, more: true }) });
    await round();
    expect(bodies.at(-1)).toMatchObject({ since: 0, after: -1 });
    answers.push("throw");
    await expect(round()).rejects.toThrow();
    expect(bodies.at(-1)).toMatchObject({ since: 0, after: 100 });
    answers.push({ body: roundBody({ rev: 500, latestRev: 500 }) });
    await round();
    await round();
    expect(bodies.at(-2)).toMatchObject({ since: 0, after: 100 });
  });

  it("past the floor: full pull, and what the server no longer holds goes", async () => {
    const { store, answers, round, bodies } = harness();
    const id = read(store, 2, 10);
    answers.push({
      body: roundBody({
        results: plain<Row[]>(
          store.dirtyRows().map((r) => ({
            id: r.kind === "session.upsert" ? r.id : `progress:${r.surah}`,
            status: "applied",
            stamps:
              r.kind === "session.upsert"
                ? { identity: r.identityStamp, cursor: r.cursorStamp, lifecycle: r.lifecycleStamp }
                : null,
          })),
        ),
        rev: 10,
        latestRev: 10,
      }),
    });
    await round();
    expect(store.open.map((t) => t.id)).toEqual([id]);
    answers.push({ body: roundBody({ rev: 10, latestRev: 10 }) });
    const old = await round();
    expect(old.more).toBe(false);

    answers.push({ body: roundBody({ rev: 50, latestRev: 50, tombstoneFloor: 40 }) });
    const reset = await round();
    expect(reset.more).toBe(true);
    answers.push({ body: roundBody({ rev: 50, latestRev: 50, tombstoneFloor: 40 }) });
    await round();
    expect(bodies.at(-1)).toMatchObject({ since: 0 });
    expect(store.open).toEqual([]);
  });

  it("a restored server forces a full pull and re-push", async () => {
    const { store, answers, round, bodies } = harness();
    read(store, 2, 10);
    await round();
    expect(store.dirtyRows()).toEqual([]);
    answers.push({ body: roundBody({ syncEpoch: "2", rev: 1, latestRev: 1 }) });
    const res = await round();
    expect(res.more).toBe(true);
    expect(store.dirtyRows().some((r) => r.kind === "session.upsert")).toBe(true);
    await round();
    expect(bodies.at(-1)).toMatchObject({ since: 0 });
  });

  it("an unknown enum shows a neutral default and a later round keeps working", async () => {
    const { store, answers, round } = harness();
    answers.push({
      body: roundBody({
        sessions: [remote(RID, { origin: "watch-face", device: "watch", extraField: 1 })],
        rev: 5,
        latestRev: 5,
      }),
    });
    await round();
    expect(store.open[0]).toMatchObject({ origin: "link", device: "desktop" });
    expect(store.open[0]?.extras).toEqual({ extraField: 1 });
  });

  it("a merge keeps ended threads ended when another device's cursor lands", async () => {
    const { store, answers, round } = harness();
    const id = read(store, 2, 10);
    store.dismiss(id);
    await round();
    const later = `${Date.now() + 5000}-0000-other`;
    const row = remote(id, {
      surah: 2,
      ayah: 99,
      cursorStamp: later,
      state: "open",
      lifecycleStamp: "0000000000001-0000-x",
    });
    answers.push({ body: roundBody({ sessions: [row], rev: 7, latestRev: 7 }) });
    await round();
    expect(store.open).toEqual([]);
  });
});

describe("clear-all history", () => {
  const ARCHIVED = "019a0000-0000-7000-8000-00000000000a";
  const archived = (id: string) => ({
    id,
    origin: "index",
    originRef: null,
    scope: "surah:36",
    boundEnd: null,
    surah: 36,
    ayah: 9,
    localPage: null,
    ratio: null,
    sourceId: null,
    device: "phone",
    deviceId: "other",
    startedAt: "2026-10-01T00:00:00.000Z",
    updatedAt: "2026-10-01T00:00:00.000Z",
    endedAt: "2026-10-01T00:00:00.000Z",
    endReason: "completed",
    state: "ended",
    identityStamp: "1000-0000-other",
    cursorStamp: "1000-0000-other",
    lifecycleStamp: "1000-0000-other",
    rev: 2,
  });

  it("tombstones every ended thread, server pages included, and syncs the deletes", async () => {
    const { store, round, bodies } = harness(7, [
      { sessions: [archived(ARCHIVED)], next: "c1" },
      { sessions: [], next: null },
    ]);
    const done = read(store, 2, 10);
    store.dismiss(done);
    const open = read(store, 3, 4);
    await round();

    const cleared = await store.clearHistory();
    expect(cleared?.threads.map((t) => t.id).sort()).toEqual([done, ARCHIVED].sort());
    expect(store.archive).toMatchObject({ items: [], next: null, loaded: true });
    expect(store.open.map((t) => t.id)).toEqual([open]);
    expect(store.dirtyRows().find((r) => r.kind === "session.upsert" && r.id === done)).toMatchObject({
      state: "deleted",
    });

    await round();
    const sent = bodies.at(-1)?.mutations as Row[];
    expect(sent.find((m) => m.id === done)).toMatchObject({ state: "deleted" });
    expect(sent.find((m) => m.id === ARCHIVED)).toMatchObject({ state: "deleted" });
    expect(store.dirtyRows().filter((r) => r.kind === "session.upsert")).toEqual([]);
  });

  it("undo writes the threads back with fresh stamps, and they sync", async () => {
    const { store, round, bodies } = harness(7, [{ sessions: [], next: null }]);
    const done = read(store, 2, 10);
    store.dismiss(done);
    await round();
    const cleared = await store.clearHistory();
    expect(cleared).not.toBeNull();
    if (cleared === null) return;

    store.restoreHistory(cleared);
    expect(store.archive.items.map((t) => t.id)).toEqual([done]);
    const back = store.dirtyRows().find((r) => r.kind === "session.upsert" && r.id === done);
    expect(back).toMatchObject({ state: "ended", endReason: "dismissed" });
    expect(back?.kind === "session.upsert" && back.lifecycleStamp).not.toBe(cleared.threads[0]?.lifecycleStamp);
    await round();
    const sent = bodies.at(-1)?.mutations as Row[];
    expect(sent.find((m) => m.id === done)).toMatchObject({ state: "ended" });
  });

  it("clears nothing when the history cannot be read whole", async () => {
    const { store, round } = harness(7, []);
    const done = read(store, 2, 10);
    store.dismiss(done);
    await round();
    expect(await store.clearHistory()).toBeNull();
    expect(store.dirtyRows()).toEqual([]);
    expect(store.archive.items).toEqual([]);
  });
});

describe("accounts", () => {
  it("signing in folds the device's threads in with their own time", () => {
    const auth = signedOut();
    const registered: RegisteredSyncDomain[] = [];
    const store = new SessionsStore({
      engine: { flush: () => Promise.resolve(undefined), start: () => () => undefined },
      auth: {
        unsafeRequest: () => Promise.resolve({ ok: false, status: 500, data: null, error: null, rotated: false }),
        get: <T>(): Promise<{ ok: boolean; data?: T | null }> => Promise.resolve({ ok: false }),
      },
      state: auth,
      register: (domain) => registered.push(domain),
      unregister: () => undefined,
    });
    store.enter(surah(18));
    store.cursor(18, 10, null);
    store.dismissOffer();
    const local = store.open[0];
    expect(local?.cursorStamp).toBeNull();
    auth.authenticated = true;
    auth.user = { id: 9 };
    store.onAuthTransition();
    expect(localStorage.getItem("easyquran.sessions.local")).toBeNull();
    const rows = store.dirtyRows();
    expect(rows.find((r) => r.kind === "session.upsert")).toMatchObject({
      surah: 18,
      ayah: 10,
      cursorStamp: expect.stringMatching(/^\d{13}-0000-/u),
    });
    expect(registered.map((d) => d.name)).toEqual(["sessions.user:9"]);
  });

  it("two accounts on one device share no rows or device id", () => {
    const first = harness(7);
    read(first.store, 2, 5);
    first.store.dismiss(first.store.open[0]?.id ?? "");
    const second = harness(9);
    expect(second.store.dirtyRows()).toEqual([]);
    expect(localStorage.getItem("easyquran.device.id.7")).not.toBe(localStorage.getItem("easyquran.device.id.9"));
  });

  it("a store newer than this build is left alone and sync pauses", () => {
    const newer = JSON.stringify({ v: 99, threads: [], progress: {} });
    localStorage.setItem("easyquran.sessions.7", newer);
    const { store } = harness();
    read(store, 2, 5);
    expect(localStorage.getItem("easyquran.sessions.7")).toBe(newer);
  });
});

describe("protocol repairs", () => {
  const RID = "019a0000-0000-7000-8000-00000000000b";
  const fromServer = () => ({
    id: RID,
    origin: "index",
    scope: "surah:9",
    surah: 9,
    ayah: 4,
    device: "phone",
    startedAt: new Date().toISOString(),
    updatedAt: new Date().toISOString(),
    state: "open",
    identityStamp: `${Date.now()}-0000-other`,
    cursorStamp: `${Date.now()}-0000-other`,
    lifecycleStamp: `${Date.now()}-0000-other`,
  });
  const refuseAll = (store: SessionsStore) =>
    plain<Row[]>(
      store.dirtyRows().flatMap((row) => (row.kind === "session.upsert" ? [{ id: row.id, status: "superseded" }] : [])),
    );

  function signedOutReload() {
    const auth = signedOut();
    const store = new SessionsStore({
      engine: { flush: () => Promise.resolve(undefined), start: () => () => undefined },
      auth: {
        unsafeRequest: () => Promise.resolve({ ok: false, status: 500, data: null, error: null, rotated: false }),
        get: <T>(): Promise<{ ok: boolean; data?: T | null }> => Promise.resolve({ ok: false }),
      },
      state: auth,
      register: () => undefined,
      unregister: () => undefined,
    });
    const signIn = () => {
      auth.authenticated = true;
      auth.user = { id: 7 };
      store.onAuthTransition();
    };
    return { store, signIn };
  }

  it("a reload that entered before the auth probe resumes the account thread", () => {
    const id = read(harness().store, 2, 120);
    sessionStorage.clear();

    const { store, signIn } = signedOutReload();
    store.enter(surah(2));
    signIn();
    expect(store.current?.id).toBe(id);
    expect(store.open.map((t) => t.id)).toEqual([id]);
    expect(store.lateResume).toMatchObject({ id, ayah: 120 });
    expect(store.offer).toBe(id);
    store.cursor(2, 122, null);
    expect(store.open).toHaveLength(1);
  });

  it("a draft that already holds reading survives the account loading", () => {
    const id = read(harness().store, 2, 120);
    sessionStorage.clear();

    const { store, signIn } = signedOutReload();
    const draft = store.enter(surah(2)).thread;
    store.noteRead(2, 3);
    signIn();
    expect(store.current?.id).toBe(draft.id);
    expect(store.open.map((t) => t.id).sort()).toEqual([id, draft.id].sort());
  });

  it("a capped progress row is still waiting", async () => {
    const { store, answers, round } = harness();
    read(store, 2, 10);
    answers.push({ body: roundBody({ results: [{ id: "progress:2", status: "capped" }] }) });
    await round();
    expect(store.dirtyRows().some((r) => r.kind === "progress.upsert")).toBe(true);
    expect(store.unsyncedCount).toBe(2);
  });

  it("a paged full pull sweeps only unseen open rows, and resumes from page one's revision", async () => {
    const { store, answers, round, bodies } = harness();
    const gone = read(store, 2, 10);
    const ended = read(store, 3, 4);
    store.dismiss(ended);
    await round();
    await round();

    answers.push({ body: roundBody({ rev: 50, latestRev: 50, tombstoneFloor: 40 }) });
    await round();
    answers.push({
      body: roundBody({ sessions: [fromServer()], rev: 45, latestRev: 50, more: true, tombstoneFloor: 40 }),
    });
    await round();
    expect(store.all.map((t) => t.id)).toContain(gone);
    answers.push({ body: roundBody({ rev: 55, latestRev: 55, tombstoneFloor: 40 }) });
    const last = await round();
    expect(last.more).toBe(true);
    expect(store.all.map((t) => t.id).sort()).toEqual([RID, ended].sort());
    expect(store.dirtyRows()).toEqual([]);
    expect(storedRow(gone)).toBeUndefined();
    await round();
    expect(bodies.at(-1)).toMatchObject({ since: 50 });
  });

  it("a row refused below the floor is restamped once, then let go", async () => {
    const { store, answers, round } = harness();
    const id = read(store, 2, 10);
    const first = storedRow(id)?.cursorStamp;
    answers.push({ body: roundBody({ results: refuseAll(store) }) });
    const retry = await round();
    expect(retry.more).toBe(true);
    expect(store.open.map((t) => t.id)).toEqual([id]);
    expect(storedRow(id)).toMatchObject({ dirty: true, restamped: true });
    expect(storedRow(id)?.cursorStamp).not.toBe(first);
    answers.push({ body: roundBody({ results: refuseAll(store) }) });
    await round();
    expect(store.all).toEqual([]);
  });

  it("a refused row the server once had is let go, not restamped", async () => {
    const { store, answers, round } = harness();
    const id = read(store, 2, 10);
    await round();
    store.cursor(2, 11, null);
    answers.push({ body: roundBody({ results: refuseAll(store) }) });
    await round();
    expect(store.all.map((t) => t.id)).not.toContain(id);
  });

  it("a tab that learns of a restore from storage marks its own rows again", async () => {
    const { store, round } = harness();
    read(store, 2, 10);
    await round();
    expect(store.unsyncedCount).toBe(0);
    const env = JSON.parse(localStorage.getItem("easyquran.sessions.7") ?? "{}") as Row;
    localStorage.setItem("easyquran.sessions.7", JSON.stringify({ ...env, epoch: "2", since: 0 }));
    window.dispatchEvent(new StorageEvent("storage", { key: "easyquran.sessions.7" }));
    expect(store.unsyncedCount).toBe(2);
  });

  it("an imported thread keeps its own age, so it cannot rewind a newer copy", () => {
    const { store } = harness();
    const updatedAt = "2026-10-01T00:00:00.000Z";
    const donor = decodeThread({ ...fromServer(), updatedAt, startedAt: updatedAt });
    if (donor === null) throw new Error("fixture thread must decode");
    expect(store.importThreads([donor])).toBe(1);
    const sent = store.dirtyRows()[0];
    const stamp = sent?.kind === "session.upsert" ? sent.cursorStamp : "";
    expect(stamp?.startsWith(String(Date.parse(updatedAt)))).toBe(true);
  });
});

describe("legacy thread ids", () => {
  const LEGACY = "c1c1c1c1-c1c1-4c1c-8c1c-c1c1c1c1c1c1";

  it("re-keys a stored v4 thread to a v7 built from startedAt, and syncs it", () => {
    const startedAt = "2026-10-01T00:00:00.000Z";
    localStorage.setItem(
      "easyquran.sessions.7",
      JSON.stringify({
        v: 2,
        threads: [
          {
            id: LEGACY,
            origin: "index",
            scope: "surah:2",
            surah: 2,
            ayah: 5,
            device: "phone",
            startedAt,
            updatedAt: startedAt,
          },
        ],
        progress: {},
      }),
    );
    const { store } = harness();
    const row = store.dirtyRows().find((r) => r.kind === "session.upsert");
    const id = row?.kind === "session.upsert" ? row.id : "";
    expect(isUuidV7(id)).toBe(true);
    expect(id.replaceAll("-", "").slice(0, 12)).toBe(Date.parse(startedAt).toString(16).padStart(12, "0"));
    expect(store.dirtyRows().some((r) => r.kind === "session.upsert" && r.id === LEGACY)).toBe(false);
  });
});

describe("what a device must not undo or lose", () => {
  const RID = "019a0000-0000-7000-8000-00000000000c";
  const at = (ms: number) => `${String(ms).padStart(13, "0")}-0000-other`;
  const tombstone = (id: string, lifecycleStamp: string) => ({
    id,
    state: "deleted",
    rev: 9,
    identityStamp: at(1),
    cursorStamp: at(1),
    lifecycleStamp,
  });

  it("a delete another tab has not sent yet stands against this tab's unsent finish", async () => {
    const { store, round } = harness();
    const id = read(store, 2, 10);
    await round();
    store.dismiss(id);
    const env = JSON.parse(localStorage.getItem("easyquran.sessions.7") ?? "{}") as { threads: Row[] };
    const threads = env.threads.map((t) => ({
      ...t,
      state: "deleted",
      endedAt: null,
      endReason: null,
      lifecycleStamp: at(Date.now() - 60_000),
      dirty: true,
    }));
    localStorage.setItem("easyquran.sessions.7", JSON.stringify({ ...env, threads }));
    window.dispatchEvent(new StorageEvent("storage", { key: "easyquran.sessions.7" }));
    expect(store.dirtyRows()).toContainEqual(expect.objectContaining({ id, state: "deleted" }));
  });

  it("an accepted end that follows an accepted delete wins, as another device's Undo", async () => {
    const { store, answers, round } = harness();
    const id = read(store, 2, 10);
    await round();
    answers.push({ body: roundBody({ sessions: [tombstone(id, at(Date.now()))], rev: 9, latestRev: 9 }) });
    await round();
    const stamp = at(Date.now() + 1000);
    const restored = {
      id,
      origin: "index",
      scope: "surah:2",
      surah: 2,
      ayah: 10,
      device: "phone",
      startedAt: new Date().toISOString(),
      updatedAt: new Date().toISOString(),
      state: "ended",
      endedAt: new Date().toISOString(),
      endReason: "completed",
      identityStamp: at(1),
      cursorStamp: stamp,
      lifecycleStamp: stamp,
    };
    answers.push({ body: roundBody({ sessions: [restored], rev: 10, latestRev: 10 }) });
    await round();
    expect(storedRow(id)).toMatchObject({ state: "ended" });
  });

  it("a delete queued by an older build is sent, then removed from the old queue", async () => {
    const queued = [{ payload: { kind: "session.delete", id: RID, updatedAt: "2026-11-01T00:00:00.000Z" } }];
    const clear = vi.fn(() => Promise.resolve());
    const { round, bodies } = harness(7, [], { queued: () => Promise.resolve(queued), clear });
    await round();
    expect(bodies[0]?.mutations).toEqual([
      { kind: "session.upsert", id: RID, state: "deleted", lifecycleStamp: expect.any(String) },
    ]);
    expect(clear).toHaveBeenCalledWith("sessions.user:7");
  });

  it.each([
    { history: true, kept: false },
    { history: false, kept: true },
  ])("a full pull drops a finished thread the server lost only when it names history", async ({ history, kept }) => {
    const { store, answers, round } = harness();
    const id = read(store, 3, 4);
    store.dismiss(id);
    await round();
    answers.push({ body: roundBody({ rev: 50, latestRev: 50, tombstoneFloor: 40 }) });
    await round();
    answers.push({ body: roundBody({ rev: 50, latestRev: 50, tombstoneFloor: 40, history }) });
    await round();
    expect(storedRow(id) !== undefined).toBe(kept);
  });

  it("a failed account write at sign-in keeps the guest copy", () => {
    const auth = signedOut();
    const store = new SessionsStore({
      engine: { flush: () => Promise.resolve(undefined), start: () => () => undefined },
      auth: {
        unsafeRequest: () => Promise.resolve({ ok: false, status: 500, data: null, error: null, rotated: false }),
        get: <T>(): Promise<{ ok: boolean; data?: T | null }> => Promise.resolve({ ok: false }),
      },
      state: auth,
      register: () => undefined,
      unregister: () => undefined,
    });
    const id = read(store, 18, 10);
    const real = localStorage;
    vi.stubGlobal("localStorage", {
      getItem: (key: string) => real.getItem(key),
      setItem: (key: string, value: string) => {
        if (key === "easyquran.sessions.9") throw new DOMException("full", "QuotaExceededError");
        real.setItem(key, value);
      },
      removeItem: (key: string) => real.removeItem(key),
    });
    try {
      auth.authenticated = true;
      auth.user = { id: 9 };
      store.onAuthTransition();
    } finally {
      vi.unstubAllGlobals();
    }
    expect(storedRow(id, "local")).toMatchObject({ surah: 18, ayah: 10 });
  });
});
