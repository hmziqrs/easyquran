import { describe, it, expect, beforeEach, afterEach, vi } from "vitest";

const flag = vi.hoisted(() => ({ value: true }));
vi.mock("$app/env", () => ({
  get browser() {
    return flag.value;
  },
}));
vi.mock("$app/env/public", () => ({
  PUBLIC_API_BASE_URL: undefined,
  PUBLIC_QURAN_API_BASE: undefined,
  PUBLIC_ENV: "local",
  PUBLIC_FCM_VAPID_KEY: undefined,
}));

import type { AuthStatus } from "#lib/auth/auth-state.svelte.js";

import { createAnnotations } from "#lib/stores/annotations.svelte.js";
import { createReaderCore, type Persisted, READER_SCHEMA_VERSION } from "#lib/stores/reader-core.svelte.js";
import {
  createReaderPersistence,
  decodeNotes,
  decodeReader,
  type NotesOwnerSource,
} from "#lib/stores/reader-persistence.svelte.js";

const KEY = "easyquran.reader";
const NOTES_KEY_LOCAL = "easyquran.notes.local";

interface FakeAuthState {
  status: AuthStatus;
  user: { id: number } | null;
  sessionHint: { nonce: string; userId: number | null } | null;
}

function fakeAuth(initial: AuthStatus = "anonymous") {
  const source: FakeAuthState = {
    status: initial,
    user: null,
    sessionHint: null,
  };
  const stub: NotesOwnerSource = {
    get status() {
      return source.status;
    },
    get user() {
      return source.user;
    },
    get sessionHint() {
      return source.sessionHint;
    },
  };
  return { source, stub };
}

function readNotes(owner = "local") {
  const envelope = decodeNotes(JSON.parse(window.localStorage.getItem(`easyquran.notes.${owner}`) ?? "null"));
  return envelope === undefined ? null : { v: envelope.v, notes: envelope.notes };
}

function readMeta(owner = "local") {
  return decodeNotes(JSON.parse(window.localStorage.getItem(`easyquran.notes.${owner}`) ?? "null"))?.meta ?? {};
}

describe("decodeReader", () => {
  it("preserves a fully valid blob and ignores the retired v≤5 position/bookmark fields", () => {
    const out = decodeReader({
      v: 1,
      current: 2,
      fontSize: 40,
      mode: "reading",
      bookmarks: { "1:1": true },
      notes: { "3:3": "hi" },
      lastRead: { num: 4, n: 5 },
    });
    expect(out).toEqual({ current: 2, fontSize: 40, mode: "reading", notes: { "3:3": "hi" } });
  });

  it("decodes a future-version blob tolerantly (known fields kept, never wiped)", () => {
    expect(decodeReader({ v: 99, current: 2 })).toEqual({ current: 2 });
    expect(decodeReader({ v: "2" })).toEqual({});
  });

  it("migrates a legacy (versionless) blob forward", () => {
    const out = decodeReader({ current: 3, mode: "verse" });
    expect(out).toEqual({ current: 3, mode: "verse" });
  });

  it("drops out-of-range current/fontSize and invalid mode", () => {
    const out = decodeReader({
      current: 999,
      fontSize: 9,
      mode: "scrolled",
    });
    expect(out.current).toBeUndefined();
    expect(out.fontSize).toBeUndefined();
    expect(out.mode).toBeUndefined();
  });

  it("returns {} for non-object blobs", () => {
    expect(decodeReader(null)).toEqual({});
    expect(decodeReader("nope")).toEqual({});
    expect(decodeReader(undefined)).toEqual({});
  });

  it("upgrades a v1 blob keeping user data; new fields absent until defaulted on hydrate", () => {
    const out = decodeReader({ v: 1, current: 2, notes: { "2:255": "kursi" } });
    expect(out).toEqual({ current: 2, notes: { "2:255": "kursi" } });
    expect(out.translationFamily).toBeUndefined();
  });

  it("decodes v3 arabicFont from the allowlist and drops unknown ids", () => {
    expect(decodeReader({ v: 3, arabicFont: "scheherazade-new" }).arabicFont).toBe("scheherazade-new");
    expect(decodeReader({ v: 3, arabicFont: "noto-naskh-arabic" }).arabicFont).toBe("noto-naskh-arabic");
    expect(decodeReader({ v: 3, arabicFont: "amiri" }).arabicFont).toBe("amiri");
    expect(decodeReader({ v: 3, arabicFont: "kufi" }).arabicFont).toBeUndefined();
    expect(decodeReader({ v: 3, arabicFont: 7 }).arabicFont).toBeUndefined();
  });

  it("decodes the v4 arabicScript field with allowlist + v3 default", () => {
    expect(decodeReader({ arabicScript: "tajweed" }).arabicScript).toBe("tajweed");
    expect(decodeReader({ arabicScript: "indopak" }).arabicScript).toBe("indopak");
    expect(decodeReader({ v: 3 }).arabicScript).toBeUndefined();
    expect(decodeReader({ arabicScript: "coptic" }).arabicScript).toBeUndefined();
  });

  it("decodes the v5 translationFamily with an allowlist", () => {
    expect(decodeReader({ translationFamily: "serif" }).translationFamily).toBe("serif");
    expect(decodeReader({ translationFamily: "mono" }).translationFamily).toBeUndefined();
    expect(decodeReader({ v: 4 }).translationFamily).toBeUndefined();
  });

  it("decodeNotes accepts the v1 envelope and rejects everything else", () => {
    expect(decodeNotes({ v: 1, notes: { "1:1": "hi" } })).toEqual({
      v: 1,
      notes: { "1:1": "hi" },
      meta: {},
    });
    expect(decodeNotes({ v: 2, notes: {} })).toBeUndefined();
    expect(decodeNotes({ notes: { "1:1": "hi" } })).toBeUndefined();
    expect(decodeNotes("nope")).toBeUndefined();
    expect(decodeNotes(null)).toBeUndefined();
    expect(decodeNotes({ v: 1, notes: 5 })?.notes).toEqual({});
  });

  it("decodes v3 translationSize only inside the 13-28 bounds", () => {
    expect(decodeReader({ v: 3, translationSize: 13 }).translationSize).toBe(13);
    expect(decodeReader({ v: 3, translationSize: 28 }).translationSize).toBe(28);
    expect(decodeReader({ v: 3, translationSize: 12 }).translationSize).toBeUndefined();
    expect(decodeReader({ v: 3, translationSize: 29 }).translationSize).toBeUndefined();
    expect(decodeReader({ v: 3, translationSize: "17" }).translationSize).toBeUndefined();
  });

  it("handles schema versions explicitly: past/current decode, future decodes known fields, garbage rejects", () => {
    expect(decodeReader({ v: 1, current: 2, arabicFont: "amiri" })).toMatchObject({
      current: 2,
      arabicFont: "amiri",
    });
    expect(decodeReader({ v: 3, current: 2, translationSize: 18 })).toMatchObject({
      current: 2,
      translationSize: 18,
    });
    expect(decodeReader({ v: READER_SCHEMA_VERSION + 1, current: 3, arabicFont: "noto-naskh-arabic" })).toMatchObject({
      current: 3,
      arabicFont: "noto-naskh-arabic",
    });
    expect(decodeReader({ v: "2", current: 2 })).toEqual({});
    expect(decodeReader({ v: 0, current: 2 })).toEqual({});
  });
});

describe("createReaderPersistence scheduling", () => {
  beforeEach(() => {
    flag.value = true;
    vi.useFakeTimers();
    window.localStorage.clear();
  });
  afterEach(() => vi.useRealTimers());

  const read = (): Persisted | null => {
    const parsed: Persisted | null = JSON.parse(window.localStorage.getItem(KEY) ?? "null");
    return parsed;
  };

  it("writeNow() persists the durable blob immediately", () => {
    const core = createReaderCore();
    const persistence = createReaderPersistence(core);
    persistence.hydrate();
    core.s.current = 7;
    persistence.writeNow();
    expect(read()).toMatchObject({ v: READER_SCHEMA_VERSION, current: 7 });
    persistence.dispose();
  });

  it("round-trips translationFamily through writeBlob and re-decode", () => {
    const core = createReaderCore();
    const persistence = createReaderPersistence(core);
    persistence.hydrate();
    core.s.arabicFont = "scheherazade-new";
    core.s.translationSize = 21;
    core.s.translationFamily = "serif";
    persistence.writeNow();
    const stored = JSON.parse(window.localStorage.getItem(KEY) ?? "null") as Persisted;
    expect(stored.arabicFont).toBe("scheherazade-new");
    expect(stored.translationSize).toBe(21);
    expect(stored.translationFamily).toBe("serif");
    expect(stored).not.toHaveProperty("notes");
    const decoded = decodeReader(stored);
    expect(decoded.arabicFont).toBe("scheherazade-new");
    expect(decoded.translationSize).toBe(21);
    expect(decoded.translationFamily).toBe("serif");

    const next = createReaderCore();
    const nextPersistence = createReaderPersistence(next);
    nextPersistence.hydrate();
    expect(next.s.arabicFont).toBe("scheherazade-new");
    expect(next.s.translationSize).toBe(21);
    expect(next.s.translationFamily).toBe("serif");
    nextPersistence.dispose();
    persistence.dispose();
  });

  it("writeBlob keeps v4 defaults for untouched typography fields", () => {
    const core = createReaderCore();
    const persistence = createReaderPersistence(core);
    persistence.hydrate();
    persistence.writeNow();
    expect(read()).toMatchObject({
      v: 6,
      arabicFont: "kfgqpc-hafs",
      arabicScript: "uthmani-annotated",
      translationSize: 17,
      translationFamily: "sans",
    });
    persistence.dispose();
  });

  it("scheduleNoteWrite() only writes the notes key after the trailing debounce", () => {
    const { stub } = fakeAuth();
    const core = createReaderCore();
    const persistence = createReaderPersistence(core, stub);
    persistence.hydrate();
    core.s.notes["1:1"] = "first";
    persistence.scheduleNoteWrite();
    vi.advanceTimersByTime(399);
    expect(window.localStorage.getItem(NOTES_KEY_LOCAL)).toBeNull();
    vi.advanceTimersByTime(1);
    expect(readNotes()).toEqual({ v: 1, notes: { "1:1": "first" } });
    persistence.dispose();
  });

  it("writeNow() flushes a pending note write instead of dropping it (own key, no blob write)", () => {
    const { stub } = fakeAuth();
    const core = createReaderCore();
    const persistence = createReaderPersistence(core, stub);
    persistence.hydrate();
    core.s.notes["2:2"] = "a";
    persistence.scheduleNoteWrite();
    core.s.current = 3;
    persistence.writeNow();
    expect(read()).toMatchObject({ current: 3 });
    expect(read()).not.toHaveProperty("notes");
    expect(readNotes()).toEqual({ v: 1, notes: { "2:2": "a" } });
    const blobAfter = window.localStorage.getItem(KEY);
    const notesAfter = window.localStorage.getItem(NOTES_KEY_LOCAL);
    vi.advanceTimersByTime(1000);
    expect(window.localStorage.getItem(KEY)).toBe(blobAfter);
    expect(window.localStorage.getItem(NOTES_KEY_LOCAL)).toBe(notesAfter);
    persistence.dispose();
  });

  it("flushNoteWrite() writes the notes key immediately", () => {
    const { stub } = fakeAuth();
    const core = createReaderCore();
    const persistence = createReaderPersistence(core, stub);
    persistence.hydrate();
    core.s.notes["4:4"] = "x";
    persistence.scheduleNoteWrite();
    persistence.flushNoteWrite();
    expect(readNotes()).toEqual({ v: 1, notes: { "4:4": "x" } });
    persistence.dispose();
  });

  it("hydrate() re-applies validated fields from localStorage", () => {
    window.localStorage.setItem(KEY, JSON.stringify({ v: 1, current: 5, mode: "reading", fontSize: 44 }));
    const core = createReaderCore();
    const persistence = createReaderPersistence(core);
    persistence.hydrate();
    expect(core.s.current).toBe(5);
    expect(core.s.mode).toBe("reading");
    expect(core.s.fontSize).toBe(44);
    persistence.dispose();
  });
});

describe("createReaderPersistence hydration race", () => {
  beforeEach(() => {
    flag.value = true;
    vi.useFakeTimers();
    window.localStorage.clear();
  });
  afterEach(() => vi.useRealTimers());

  const read = (): Persisted | null => {
    const parsed: Persisted | null = JSON.parse(window.localStorage.getItem(KEY) ?? "null");
    return parsed;
  };

  it("writeNow() before hydrate() defers and never wipes stored notes", () => {
    window.localStorage.setItem(KEY, JSON.stringify({ v: 1, current: 2, notes: { "2:255": "kursi" } }));
    const { stub } = fakeAuth();
    const core = createReaderCore();
    const persistence = createReaderPersistence(core, stub);
    core.s.current = 5;
    persistence.writeNow();
    expect(read()).toMatchObject({ current: 2, notes: { "2:255": "kursi" } });
    persistence.hydrate();
    expect(core.s.notes).toEqual({ "2:255": "kursi" });
    expect(core.s.current).toBe(5);
    expect(read()).toMatchObject({ current: 5 });
    expect(read()).not.toHaveProperty("notes");
    expect(readNotes()).toEqual({ v: 1, notes: { "2:255": "kursi" } });
    persistence.dispose();
  });

  it("writeNow() before hydrate() is a no-op when nothing is stored, then reconciles on hydrate", () => {
    const core = createReaderCore();
    const persistence = createReaderPersistence(core);
    core.s.current = 9;
    persistence.writeNow();
    expect(read()).toBeNull();
    persistence.hydrate();
    expect(core.s.current).toBe(9);
    expect(read()).toMatchObject({ current: 9 });
    persistence.dispose();
  });
});

describe("createReaderPersistence cross-tab re-apply", () => {
  beforeEach(() => {
    flag.value = true;
    window.localStorage.clear();
  });

  it("re-applies v3 typography from a foreign-tab storage event", () => {
    const core = createReaderCore();
    const persistence = createReaderPersistence(core);
    persistence.hydrate();
    expect(core.s.arabicFont).toBe("kfgqpc-hafs");
    window.localStorage.setItem(
      KEY,
      JSON.stringify({
        v: 3,
        arabicFont: "scheherazade-new",
        translationSize: 21,
        mode: "reading",
      }),
    );
    window.dispatchEvent(new StorageEvent("storage", { key: KEY }));
    expect(core.s.arabicFont).toBe("scheherazade-new");
    expect(core.s.translationSize).toBe(21);
    expect(core.s.mode).toBe("reading");
    const root = document.documentElement;
    expect(root.dataset.arabicFont).toBe("scheherazade-new");
    expect(root.style.getPropertyValue("--reader-arabic-family")).toContain("Scheherazade New");
    expect(root.style.getPropertyValue("--reader-translation-size")).toBe("21px");
    persistence.dispose();
  });

  it("ignores storage events for other keys", () => {
    const core = createReaderCore();
    const persistence = createReaderPersistence(core);
    persistence.hydrate();
    window.localStorage.setItem("easyquran.prefs", JSON.stringify({ theme: "light" }));
    window.dispatchEvent(new StorageEvent("storage", { key: "easyquran.prefs" }));
    expect(core.s.arabicFont).toBe("kfgqpc-hafs");
    expect(core.s.translationSize).toBe(17);
    persistence.dispose();
  });

  it("survives a previous-build tab rewriting the blob v4-shaped (EC-54)", () => {
    const { stub } = fakeAuth();
    const core = createReaderCore();
    const persistence = createReaderPersistence(core, stub);
    persistence.hydrate();
    core.s.translationFamily = "serif";
    persistence.writeNow();
    window.localStorage.setItem(
      KEY,
      JSON.stringify({ v: 4, bookmarks: { "2:255": true }, notes: { "2:255": "kursi" } }),
    );
    window.dispatchEvent(new StorageEvent("storage", { key: KEY }));
    expect(core.s.translationFamily).toBe("serif");
    expect(core.s.notes).toEqual({});
    persistence.dispose();
  });
});

describe("createReaderPersistence per-owner notes (v5, EC-17)", () => {
  beforeEach(() => {
    flag.value = true;
    vi.useFakeTimers();
    window.localStorage.clear();
  });
  afterEach(() => vi.useRealTimers());

  it("seeds the owner's key from legacy blob notes exactly once (marker blocks re-seed)", () => {
    window.localStorage.setItem(
      KEY,
      JSON.stringify({ v: 4, bookmarks: { "2:255": true }, notes: { "2:255": "kursi" } }),
    );
    const { stub } = fakeAuth();
    const core = createReaderCore();
    const persistence = createReaderPersistence(core, stub);
    persistence.hydrate();
    expect(core.s.notes).toEqual({ "2:255": "kursi" });
    expect(readNotes()).toEqual({ v: 1, notes: { "2:255": "kursi" } });

    window.localStorage.setItem(NOTES_KEY_LOCAL, JSON.stringify({ v: 1, notes: {} }));
    const second = createReaderCore();
    const secondPersistence = createReaderPersistence(second, stub);
    secondPersistence.hydrate();
    expect(second.s.notes).toEqual({});
    secondPersistence.dispose();
    persistence.dispose();
  });

  it("defers the first notes load while auth is unresolved", () => {
    const { source, stub } = fakeAuth("unknown");
    const core = createReaderCore();
    const persistence = createReaderPersistence(core, stub);
    persistence.hydrate();
    expect(core.s.notes).toEqual({});
    expect(window.localStorage.getItem(NOTES_KEY_LOCAL)).toBeNull();
    source.status = "anonymous";
    persistence.syncNotesOwner();
    expect(core.s.notes).toEqual({});
    persistence.dispose();
  });

  function typeNoteWhileUnknown(sessionHint: { nonce: string; userId: number | null }) {
    const { source, stub } = fakeAuth("unknown");
    source.sessionHint = sessionHint;
    const core = createReaderCore();
    const persistence = createReaderPersistence(core, stub);
    persistence.hydrate();
    createAnnotations(core, persistence).setNote("2:2", "typed offline");
    persistence.writeNow();
    return { source, core, persistence };
  }

  it("saves a note typed while auth is unknown to the hinted account", () => {
    const { persistence } = typeNoteWhileUnknown({ nonce: "a", userId: 7 });
    expect(readNotes("7")?.notes).toEqual({ "2:2": "typed offline" });
    expect(readNotes()).toBeNull();
    persistence.dispose();
  });

  it.each([
    ["the same session resolves", "a", "7", "local"],
    ["someone else has signed in since", "b", "local", "7"],
  ])("holds an unowned note until %s", (_, resolvedNonce, owner, other) => {
    const { source, persistence } = typeNoteWhileUnknown({ nonce: "a", userId: null });
    expect(readNotes("pending")?.notes).toEqual({ "2:2": "typed offline" });
    source.status = "authenticated";
    source.user = { id: 7 };
    source.sessionHint = { nonce: resolvedNonce, userId: 7 };
    persistence.syncNotesOwner();
    expect(readNotes(owner)?.notes).toEqual({ "2:2": "typed offline" });
    expect(readNotes(other)).toBeNull();
    expect(readNotes("pending")).toBeNull();
    persistence.dispose();
  });

  it("parks each owner's notes on its own key; swaps never merge across owners (EC-17)", () => {
    const { source, stub } = fakeAuth();
    const core = createReaderCore();
    const persistence = createReaderPersistence(core, stub);
    const annotations = createAnnotations(core, persistence);
    persistence.hydrate();

    annotations.setNote("1:1", "anon note");
    persistence.writeNow();
    expect(readNotes()).toEqual({ v: 1, notes: { "1:1": "anon note" } });

    source.status = "authenticated";
    source.user = { id: 7 };
    persistence.syncNotesOwner();
    expect(core.s.notes).toEqual({});
    annotations.setNote("2:2", "account note");
    persistence.writeNow();
    expect(readNotes("7")).toEqual({ v: 1, notes: { "2:2": "account note" } });
    expect(readNotes()).toEqual({ v: 1, notes: { "1:1": "anon note" } });

    source.status = "anonymous";
    source.user = null;
    persistence.syncNotesOwner();
    expect(core.s.notes).toEqual({ "1:1": "anon note" });
    persistence.dispose();
  });

  it("getNote() surfaces the current owner's notes after a transition (read path, EC-17)", () => {
    window.localStorage.setItem("easyquran.notes.7", JSON.stringify({ v: 1, notes: { "3:3": "account" } }));
    window.localStorage.setItem(NOTES_KEY_LOCAL, JSON.stringify({ v: 1, notes: { "3:3": "local" } }));
    const { source, stub } = fakeAuth();
    const core = createReaderCore();
    const persistence = createReaderPersistence(core, stub);
    const annotations = createAnnotations(core, persistence);
    persistence.hydrate();
    expect(annotations.getNote("3:3")).toBe("local");
    source.status = "authenticated";
    source.user = { id: 7 };
    persistence.syncNotesOwner();
    expect(annotations.getNote("3:3")).toBe("account");
    persistence.dispose();
  });

  it("getNote() is a pure read: an auth change alone writes no notes state or storage (bug A)", () => {
    window.localStorage.setItem("easyquran.notes.7", JSON.stringify({ v: 1, notes: { "3:3": "account" } }));
    const { source, stub } = fakeAuth();
    const core = createReaderCore();
    const persistence = createReaderPersistence(core, stub);
    const annotations = createAnnotations(core, persistence);
    persistence.hydrate();
    const setItem = vi.spyOn(Storage.prototype, "setItem");
    const before = core.s.notes;
    source.status = "authenticated";
    source.user = { id: 7 };
    expect(annotations.getNote("3:3")).toBe("");
    expect(annotations.getNoteMeta("3:3")).toBeNull();
    expect(core.s.notes).toBe(before);
    expect(setItem).not.toHaveBeenCalled();
    setItem.mockRestore();
    persistence.dispose();
  });

  it("re-applies notes from a foreign-tab storage event on the active owner key", () => {
    const { stub } = fakeAuth();
    const core = createReaderCore();
    const persistence = createReaderPersistence(core, stub);
    persistence.hydrate();
    window.localStorage.setItem(NOTES_KEY_LOCAL, JSON.stringify({ v: 1, notes: { "9:9": "tab2" } }));
    window.dispatchEvent(new StorageEvent("storage", { key: NOTES_KEY_LOCAL }));
    expect(core.s.notes).toEqual({ "9:9": "tab2" });
    persistence.dispose();
  });
});

describe("notes with per-note context (F3)", () => {
  beforeEach(() => {
    flag.value = true;
    vi.useFakeTimers();
    window.localStorage.clear();
  });
  afterEach(() => vi.useRealTimers());

  function openStore() {
    const { stub } = fakeAuth();
    const core = createReaderCore();
    const persistence = createReaderPersistence(core, stub);
    const annotations = createAnnotations(core, persistence);
    persistence.hydrate();
    return { core, persistence, annotations };
  }

  it("records the source and last-edit time when a note is saved", () => {
    vi.setSystemTime(new Date("2026-03-01T10:00:00Z"));
    const { core, persistence, annotations } = openStore();
    annotations.setNote("2:255", "throne verse", "en.sahih");
    expect(core.s.noteMeta["2:255"]).toEqual({
      updatedAt: Date.parse("2026-03-01T10:00:00Z"),
      sourceId: "en.sahih",
    });
    persistence.flushNoteWrite();
    expect(readMeta()).toEqual({
      "2:255": { updatedAt: Date.parse("2026-03-01T10:00:00Z"), sourceId: "en.sahih" },
    });
    persistence.dispose();
  });

  it("lists notes in mushaf order with their context and treats empty text as delete", () => {
    const { annotations, persistence } = openStore();
    annotations.setNote("2:255", "second", null);
    annotations.setNote("1:1", "first", "en.sahih");
    expect(annotations.noteEntries.map((n) => n.key)).toEqual(["1:1", "2:255"]);
    expect(annotations.noteEntries[0]).toMatchObject({ text: "first", sourceId: "en.sahih" });
    annotations.setNote("1:1", "", null);
    expect(annotations.noteEntries.map((n) => n.key)).toEqual(["2:255"]);
    expect(annotations.getNoteMeta("1:1")).toBeNull();
    persistence.dispose();
  });

  it("removeNote then restoreNote brings back text and the original timestamp", () => {
    vi.setSystemTime(new Date("2026-04-01T08:00:00Z"));
    const { annotations, persistence } = openStore();
    annotations.setNote("3:3", "keep me", "en.sahih");
    const original = annotations.getNoteMeta("3:3");
    vi.setSystemTime(new Date("2026-04-02T08:00:00Z"));
    const snapshot = annotations.removeNote("3:3");
    expect(snapshot).toEqual({ text: "keep me", meta: original });
    expect(annotations.getNote("3:3")).toBe("");
    expect(annotations.removeNote("3:3")).toBeNull();
    if (snapshot === null) throw new Error("expected a snapshot");
    annotations.restoreNote("3:3", snapshot);
    expect(annotations.getNote("3:3")).toBe("keep me");
    expect(annotations.getNoteMeta("3:3")).toEqual(original);
    persistence.dispose();
  });

  it("hydrates per-note context from a stored envelope and keeps v1 notes without it", () => {
    window.localStorage.setItem(
      NOTES_KEY_LOCAL,
      JSON.stringify({
        v: 1,
        notes: { "1:1": "old", "2:2": "new" },
        meta: { "2:2": { updatedAt: 1234, sourceId: "ur.jalandhry" } },
      }),
    );
    const { core, persistence } = openStore();
    expect(core.s.noteMeta).toEqual({ "2:2": { updatedAt: 1234, sourceId: "ur.jalandhry" } });
    expect(core.s.notes).toEqual({ "1:1": "old", "2:2": "new" });
    persistence.dispose();
  });

  it("decodeNotes drops malformed meta entries", () => {
    expect(
      decodeNotes({
        v: 1,
        notes: { "1:1": "x" },
        meta: { "1:1": { updatedAt: "soon" }, "2:2": "nope" },
      })?.meta,
    ).toEqual({});
  });
});
