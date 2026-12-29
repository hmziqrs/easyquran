import { beforeEach, describe, expect, it, vi } from "vitest";

import type { AuthRequestResult, UnsafeRequestInit } from "#lib/auth/auth-client.js";
import { asString, type JsonRecord, type JsonValue } from "#lib/storage/decoders.js";
import type { RegisteredSyncDomain } from "#lib/sync/index.js";
import { SyncPausedError } from "#lib/sync/index.js";

import {
  currentReadingBookmark,
  restoreReadingBookmark,
  setReadingBookmark,
} from "#lib/preferences/reading-bookmark.svelte.js";
import { PreferencesStore, READING_BOOKMARK_KEY } from "#lib/preferences/store.svelte.js";

vi.mock("$app/env", () => ({ browser: true }));
vi.mock("$app/env/public", () => ({
  PUBLIC_API_BASE_URL: "https://eq.test/api",
  PUBLIC_QURAN_API_BASE: undefined,
  PUBLIC_ENV: undefined,
  PUBLIC_FCM_VAPID_KEY: undefined,
}));

class FakeServer {
  rev = 0;
  rows = new Map<string, { value: JsonValue; stamp: string; rev: number }>();
  status = 200;

  handle(body: JsonRecord): JsonValue {
    const mutations: JsonRecord[] = JSON.parse(JSON.stringify(body.mutations ?? []));
    const results = mutations.map((m) => {
      const key = asString(m.key) ?? "";
      const stamp = asString(m.stamp) ?? "";
      const held = this.rows.get(key);
      if (held !== undefined && held.stamp >= stamp) {
        return { id: key, status: "superseded", stamps: { row: held.stamp } };
      }
      this.rev += 1;
      this.rows.set(key, { value: m.value ?? null, stamp, rev: this.rev });
      return { id: key, status: "applied", stamps: { row: stamp } };
    });
    const since = Number(body.since ?? 0);
    const preferences = [...this.rows.entries()]
      .filter(([, row]) => row.rev > since)
      .map(([key, row]) => ({ key, ...row }));
    return JSON.parse(
      JSON.stringify({
        serverTime: Date.now(),
        syncEpoch: "1",
        results,
        preferences,
        rev: this.rev,
        latestRev: this.rev,
        more: false,
      }),
    ) as JsonValue;
  }
}

function storageOf(local: Map<string, string>) {
  return {
    get length() {
      return local.size;
    },
    key: (index: number) => [...local.keys()][index] ?? null,
    getItem: (key: string) => local.get(key) ?? null,
    setItem: (key: string, value: string) => void local.set(key, value),
    removeItem: (key: string) => void local.delete(key),
  };
}

function device(server: FakeServer, userId: number | null = 7, local = new Map<string, string>()) {
  const swap = () => vi.stubGlobal("localStorage", storageOf(local));
  swap();
  const registered: RegisteredSyncDomain[] = [];
  const auth: {
    authenticated: boolean;
    user: { id: number } | null;
    unknown?: boolean;
    sessionHint?: { userId: number | null } | null;
  } = {
    authenticated: userId !== null,
    user: userId === null ? null : { id: userId },
  };
  const store = new PreferencesStore({
    engine: { flush: () => Promise.resolve(), start: () => () => undefined },
    auth: {
      unsafeRequest: <T>(_path: string, init: UnsafeRequestInit) => {
        const failed = server.status !== 200;
        const data = failed ? null : server.handle(init.body as JsonRecord);
        return Promise.resolve({
          ok: !failed,
          status: server.status,
          data: data as T,
          error: null,
          rotated: false,
        } as AuthRequestResult<T>);
      },
    },
    state: auth,
    register: (domain) => registered.push(domain),
    unregister: () => undefined,
  });
  const values = new Map<string, JsonValue>();
  const defaults = new Map<string, JsonValue>();
  const unsupported = new Set<string>();
  store.addSource({
    read: () => values,
    defaults: () => defaults,
    apply: (incoming) => {
      for (const [key, value] of incoming) {
        if (key === READING_BOOKMARK_KEY || unsupported.has(key)) continue;
        values.set(key, value);
      }
    },
  });
  store.hydrate();
  const sync = () => {
    swap();
    const domain = registered.at(-1);
    if (domain?.round === undefined) throw new Error("no row domain");
    return domain.round();
  };
  const signIn = (id: number) => {
    swap();
    Object.assign(auth, { authenticated: true, unknown: false, user: { id } });
    store.onAuthTransition();
  };
  const signOut = () => {
    swap();
    Object.assign(auth, { authenticated: false, unknown: false, user: null });
    store.onAuthTransition();
  };
  return { store, sync, values, defaults, unsupported, auth, swap, signIn, signOut, registered };
}

describe("preference sync", () => {
  beforeEach(() => vi.unstubAllGlobals());

  it("two settings changed on two devices both survive", async () => {
    const server = new FakeServer();
    const a = device(server);
    const b = device(server);
    await a.sync();
    await b.sync();
    a.values.set("settings.reading.fontSize", 40);
    a.swap();
    a.store.capture();
    b.values.set("settings.appearance.theme", "dark");
    b.swap();
    b.store.capture();
    await a.sync();
    await b.sync();
    await a.sync();
    expect(a.values.get("settings.appearance.theme")).toBe("dark");
    expect(b.values.get("settings.reading.fontSize")).toBe(40);
  });

  it("an edit outranks the value it replaces even when this device's clock is behind it", async () => {
    const server = new FakeServer();
    const ahead = `${String(Date.now() + 30_000).padStart(13, "0")}-0000-other`;
    server.rows.set("k", { value: "old", stamp: ahead, rev: 1 });
    server.rev = 1;
    const held = { key: "k", value: "old", stamp: ahead, dirty: false, rejected: false };
    const local = new Map([["easyquran.preferences.7", JSON.stringify({ v: 1, rows: [held], since: 1, epoch: "1" })]]);
    const a = device(server, 7, local);
    a.swap();
    a.store.set("k", "new");
    await a.sync();
    expect(server.rows.get("k")?.value).toBe("new");
  });

  it("a layout change on one device shows on the other", async () => {
    const server = new FakeServer();
    const a = device(server);
    const b = device(server);
    await a.sync();
    await b.sync();
    a.values.set("home.layout", { widgets: ["notes"] });
    a.swap();
    a.store.capture();
    await a.sync();
    await b.sync();
    expect(b.values.get("home.layout")).toEqual({ widgets: ["notes"] });
  });

  it("a new device takes the account's values, then pushes keys the account lacks", async () => {
    const server = new FakeServer();
    const a = device(server);
    await a.sync();
    a.values.set("settings.appearance.theme", "dark");
    a.swap();
    a.store.capture();
    await a.sync();

    const b = device(server);
    b.values.set("settings.appearance.theme", "light");
    b.values.set("settings.reading.mode", "reading");
    await b.sync();
    expect(b.values.get("settings.appearance.theme")).toBe("dark");
    expect(server.rows.get("settings.appearance.theme")?.value).toBe("dark");
    await b.sync();
    expect(server.rows.get("settings.reading.mode")?.value).toBe("reading");
  });

  it("applying a remote value never echoes it back as a new write", async () => {
    const server = new FakeServer();
    const a = device(server);
    const b = device(server);
    await a.sync();
    await b.sync();
    a.values.set("settings.appearance.theme", "dark");
    a.swap();
    a.store.capture();
    await a.sync();
    await b.sync();
    b.swap();
    b.store.capture();
    expect(b.store.dirtyRows()).toEqual([]);
  });

  it("signed out, nothing syncs and sources are never captured", () => {
    const server = new FakeServer();
    const a = device(server, null);
    a.values.set("settings.appearance.theme", "dark");
    a.store.capture();
    expect(a.store.dirtyRows()).toEqual([]);
    expect(server.rows.size).toBe(0);
  });

  it("an expired session pauses and keeps dirty rows", async () => {
    const server = new FakeServer();
    const a = device(server);
    await a.sync();
    a.values.set("settings.appearance.theme", "dark");
    a.swap();
    a.store.capture();
    server.status = 401;
    await expect(a.sync()).rejects.toBeInstanceOf(SyncPausedError);
    expect(a.store.dirtyRows()).toHaveLength(1);
  });
});

describe("preferences follow the signed-in account", () => {
  beforeEach(() => vi.unstubAllGlobals());

  const THEME = "settings.appearance.theme";

  it("applies the account's stored values before anything a guest set can be captured", async () => {
    const server = new FakeServer();
    const a = device(server);
    await a.sync();
    a.values.set(THEME, "light");
    a.store.capture();
    await a.sync();

    a.signOut();
    a.values.set(THEME, "dark");
    a.signIn(7);
    expect(a.values.get(THEME)).toBe("light");
    a.store.capture();
    expect(a.store.dirtyRows()).toEqual([]);
  });

  it("unbinds on sign-out, so later writes never reach that account", async () => {
    const server = new FakeServer();
    const a = device(server);
    await a.sync();
    a.signOut();
    await expect(a.sync()).rejects.toBeInstanceOf(SyncPausedError);
    setReadingBookmark({ surah: 2, ayah: 5, sourceId: null }, a.store);
    a.values.set(THEME, "dark");
    a.store.capture();

    a.signIn(8);
    expect(currentReadingBookmark(a.store)).toMatchObject({ surah: 2 });
    a.signOut();
    a.signIn(7);
    expect(currentReadingBookmark(a.store)).toBeNull();
  });

  it("does not push an untouched default over a value another device has yet to sync", async () => {
    const server = new FakeServer();
    const a = device(server);
    a.defaults.set(THEME, "dark");
    a.values.set(THEME, "dark");
    await a.sync();
    await a.sync();
    expect(server.rows.has(THEME)).toBe(false);
  });

  it("never pushes back a value this device cannot hold", async () => {
    const server = new FakeServer();
    const a = device(server);
    await a.sync();
    a.values.set(THEME, "light");
    a.store.capture();
    await a.sync();

    const b = device(server);
    b.unsupported.add(THEME);
    b.values.set(THEME, "dark");
    await b.sync();
    b.store.capture();
    expect(b.store.dirtyRows()).toEqual([]);
  });

  it("keeps an edit made while auth is unknown and pushes it once verified", async () => {
    const server = new FakeServer();
    const a = device(server);
    await a.sync();
    a.swap();
    Object.assign(a.auth, { authenticated: false, unknown: true, user: null, sessionHint: { userId: 7 } });
    a.store.onAuthTransition();
    a.values.set(THEME, "light");
    a.store.capture();
    a.signIn(7);
    expect(a.values.get(THEME)).toBe("light");
    await a.sync();
    expect(server.rows.get(THEME)?.value).toBe("light");
  });

  it("another tab that notices a server restore re-pushes every row", async () => {
    const server = new FakeServer();
    const shared = new Map<string, string>();
    const a = device(server, 7, shared);
    await a.sync();
    a.values.set(THEME, "light");
    a.store.capture();
    await a.sync();
    const b = device(server, 7, shared);
    await b.sync();
    expect(b.store.dirtyRows()).toEqual([]);

    const key = "easyquran.preferences.7";
    const stored = JSON.parse(shared.get(key) ?? "{}") as JsonRecord;
    shared.set(key, JSON.stringify({ ...stored, epoch: "2", since: 0 }));
    window.dispatchEvent(new StorageEvent("storage", { key }));
    expect(b.store.dirtyRows().map((row) => row.key)).toContain(THEME);
  });
});

describe("reading bookmark", () => {
  beforeEach(() => vi.unstubAllGlobals());

  it("set, replace and undo", () => {
    const server = new FakeServer();
    const a = device(server);
    expect(currentReadingBookmark(a.store)).toBeNull();
    setReadingBookmark({ surah: 2, ayah: 255, sourceId: null }, a.store);
    expect(currentReadingBookmark(a.store)).toMatchObject({ surah: 2, ayah: 255 });

    const previous = setReadingBookmark({ surah: 18, ayah: 1, sourceId: "sq.nahi" }, a.store);
    expect(previous).toMatchObject({ surah: 2 });
    expect(currentReadingBookmark(a.store)).toMatchObject({ surah: 18, sourceId: "sq.nahi" });

    restoreReadingBookmark(previous, a.store);
    expect(currentReadingBookmark(a.store)).toMatchObject({ surah: 2, ayah: 255 });
  });

  it("undoing the first set clears it, on other devices too", async () => {
    const server = new FakeServer();
    const a = device(server);
    const b = device(server);
    const previous = setReadingBookmark({ surah: 2, ayah: 5, sourceId: null }, a.store);
    await a.sync();
    await b.sync();
    expect(currentReadingBookmark(b.store)).toMatchObject({ surah: 2 });
    restoreReadingBookmark(previous, a.store);
    await a.sync();
    await b.sync();
    expect(currentReadingBookmark(b.store)).toBeNull();
  });

  it("capturing other preferences never overwrites it", async () => {
    const server = new FakeServer();
    const a = device(server);
    await a.sync();
    setReadingBookmark({ surah: 2, ayah: 5, sourceId: null }, a.store);
    a.values.set("settings.reading.mode", "reading");
    a.swap();
    a.store.capture();
    expect(currentReadingBookmark(a.store)).toMatchObject({ surah: 2, ayah: 5 });
  });

  it("a signed-out bookmark folds into the account with its own time", () => {
    const server = new FakeServer();
    const a = device(server, null);
    setReadingBookmark({ surah: 36, ayah: 1, sourceId: null }, a.store);
    expect(a.store.dirtyRows()).toEqual([]);
    a.auth.authenticated = true;
    a.auth.user = { id: 7 };
    a.store.onAuthTransition();
    expect(currentReadingBookmark(a.store)).toMatchObject({ surah: 36 });
    expect(a.store.dirtyRows()).toHaveLength(1);
  });
});

describe("what a shared browser keeps after sign-out", () => {
  beforeEach(() => vi.unstubAllGlobals());

  const THEME = "settings.appearance.theme";
  const SIZE = "settings.reading.fontSize";

  it("gives the guest back their own settings, and the account its settings at the next sign-in", async () => {
    const server = new FakeServer();
    const a = device(server, null);
    a.defaults.set(THEME, "dark");
    a.defaults.set(SIZE, 33);
    a.values.set(THEME, "dark");
    a.values.set(SIZE, 27);
    a.signIn(7);
    await a.sync();
    await a.sync();
    a.values.set(THEME, "light");
    a.values.set(SIZE, 45);
    a.swap();
    a.store.capture();
    await a.sync();

    a.signOut();
    expect(a.values.get(SIZE)).toBe(27);
    expect(a.values.get(THEME)).toBe("dark");

    a.signIn(8);
    expect(a.values.get(SIZE)).toBe(27);
    a.signOut();

    a.signIn(7);
    expect(a.values.get(SIZE)).toBe(45);
    expect(a.values.get(THEME)).toBe("light");
  });

  it("keeps an account change that had not been captured when the session ended", async () => {
    const server = new FakeServer();
    const a = device(server);
    await a.sync();
    await a.sync();
    a.values.set(THEME, "light");
    a.swap();
    a.store.noteChanged();
    a.signOut();
    a.signIn(7);
    await a.sync();
    expect(server.rows.get(THEME)?.value).toBe("light");
  });

  it("another tab's sign-out is never captured into the account", async () => {
    const server = new FakeServer();
    const shared = new Map<string, string>();
    const a = device(server, 7, shared);
    a.defaults.set(THEME, "dark");
    a.values.set(THEME, "dark");
    await a.sync();
    a.values.set(THEME, "light");
    a.swap();
    a.store.capture();
    await a.sync();
    const b = device(server, 7, shared);
    b.values.set(THEME, "light");
    b.defaults.set(THEME, "dark");
    await b.sync();

    a.signOut();
    b.swap();
    b.values.set(THEME, "dark");
    b.store.capture();
    expect(b.store.dirtyRows()).toEqual([]);
  });

  it("an unproven guest bookmark stays behind when a different account signs in", () => {
    const server = new FakeServer();
    const local = new Map<string, string>([
      ["easyquran.sync.clock.7", "{}"],
      [
        "easyquran.preferences.local",
        JSON.stringify({
          v: 1,
          rows: [{ key: READING_BOOKMARK_KEY, value: { surah: 2, ayah: 5, sourceId: null, setAt: 1 } }],
        }),
      ],
    ]);
    const a = device(server, null, local);
    a.signIn(8);
    expect(currentReadingBookmark(a.store)).toBeNull();
    a.signOut();
    expect(currentReadingBookmark(a.store)).toMatchObject({ surah: 2, ayah: 5 });
    a.signIn(7);
    expect(currentReadingBookmark(a.store)).toMatchObject({ surah: 2, ayah: 5 });
  });

  it("a bookmark set while signed out still folds in beside another account's traces", () => {
    const server = new FakeServer();
    const a = device(server, null, new Map([["easyquran.sync.clock.7", "{}"]]));
    setReadingBookmark({ surah: 36, ayah: 1, sourceId: null }, a.store);
    a.signIn(8);
    expect(currentReadingBookmark(a.store)).toMatchObject({ surah: 36 });
  });
});
