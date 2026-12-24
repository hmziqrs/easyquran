import { browser } from "$app/env";

import { type AuthStatus, authState, type SessionHint } from "#lib/auth/auth-state.svelte.js";
import { ARABIC_FONT_IDS, type ArabicFontId, type TranslationFamily } from "#lib/config/reader-fonts.js";
import type { QuranSourceId } from "#lib/data/quran-types.js";
import type { VerseKey } from "#lib/data/quran.js";
import { clientQuranEnvironment } from "#lib/quran/client-environment.js";
import { isScriptEnabled } from "#lib/quran/script-availability.js";
import {
  asLiteral,
  asNumber,
  asObject,
  asString,
  asStringRecord,
  onPageHide,
  onStorageKey,
  readJSON,
  readRaw,
  removeJSON,
  trailingDebounce,
  tryWriteJSON,
  writeJSON,
  writeRaw,
} from "#lib/storage/index.js";

import {
  ARABIC_FONT_MAX,
  ARABIC_FONT_MIN,
  ARABIC_SCRIPT_VALUES,
  NOTE_PERSIST_DEBOUNCE_MS,
  SURAH_COUNT,
  READER_MODE_VALUES,
  TRANSLATION_FAMILY_VALUES,
  TRANSLATION_FONT_MAX,
  TRANSLATION_FONT_MIN,
  type NoteMeta,
  type Persisted,
  type ReaderCore,
  type ReaderMode,
} from "./reader-core.svelte";
import { applyReaderPresentation } from "./reader-presentation";

const STORAGE_KEY = "easyquran.reader";

const NOTES_SCHEMA_VERSION = 1;
const LOCAL_NOTES_OWNER = "local";
const PENDING_NOTES_OWNER = "pending";
const LEGACY_NOTES_SEEDED_KEY = "eq.notes.legacy-seeded";
const SIZES_EVENT = "easyquran:reader-sizes";

let noteWriteFailed: (() => void) | null = null;

export function onNoteWriteFailed(listener: () => void): () => void {
  noteWriteFailed = listener;
  return () => {
    noteWriteFailed = null;
  };
}

export interface ReaderSizes {
  readonly fontSize: number;
  readonly translationSize: number;
}

export function setReaderSizes(sizes: ReaderSizes): void {
  if (browser) window.dispatchEvent(new CustomEvent<ReaderSizes>(SIZES_EVENT, { detail: sizes }));
}

function notesKeyFor(owner: string): string {
  return `easyquran.notes.${owner}`;
}

export interface NotesEnvelope {
  v: number;
  notes: Record<VerseKey, string>;
  meta: Record<VerseKey, NoteMeta>;
}

export interface NotesOwnerSource {
  readonly status: AuthStatus;
  readonly user: { readonly id: number } | null;
  readonly sessionHint: SessionHint | null;
}

function decodeNoteMeta(raw: unknown): NoteMeta | null {
  const entry = asObject(raw);
  if (!entry) return null;
  const updatedAt = asNumber(entry.updatedAt, 0, Number.MAX_SAFE_INTEGER);
  if (updatedAt === undefined) return null;
  return { updatedAt, sourceId: asString(entry.sourceId) ?? null };
}

function decodeMeta(raw: unknown): NotesEnvelope["meta"] {
  const record = asObject(raw);
  if (!record) return {};
  return Object.fromEntries(
    Object.entries(record).flatMap(([key, value]) => {
      const meta = decodeNoteMeta(value);
      return meta === null ? [] : [[key, meta]];
    }),
  );
}

export function decodeNotes(raw: unknown): NotesEnvelope | undefined {
  const stored = asObject(raw);
  if (!stored) return undefined;
  if (stored.v !== NOTES_SCHEMA_VERSION) return undefined;
  return {
    v: NOTES_SCHEMA_VERSION,
    notes: asStringRecord(asObject(stored.notes) ?? {}),
    meta: decodeMeta(stored.meta),
  };
}

export function decodeReader(raw: unknown): Partial<Persisted> {
  const stored = asObject(raw);
  if (!stored) return {};

  if (stored.v !== undefined && !asNumber(stored.v, 1, Number.POSITIVE_INFINITY)) return {};

  const out: Partial<Persisted> = {};

  const current = asNumber(stored.current, 1, SURAH_COUNT);
  if (current !== undefined) out.current = current;

  const fontSize = asNumber(stored.fontSize, ARABIC_FONT_MIN, ARABIC_FONT_MAX);
  if (fontSize !== undefined) out.fontSize = fontSize;

  const arabicFont = asLiteral<ArabicFontId>(stored.arabicFont, ARABIC_FONT_IDS);
  if (arabicFont) out.arabicFont = arabicFont;

  const arabicScript = asLiteral<QuranSourceId>(stored.arabicScript, ARABIC_SCRIPT_VALUES);
  if (arabicScript) out.arabicScript = arabicScript;

  const translationSize = asNumber(stored.translationSize, TRANSLATION_FONT_MIN, TRANSLATION_FONT_MAX);
  if (translationSize !== undefined) out.translationSize = translationSize;

  const translationFamily = asLiteral<TranslationFamily>(stored.translationFamily, TRANSLATION_FAMILY_VALUES);
  if (translationFamily) out.translationFamily = translationFamily;

  const mode = asLiteral<ReaderMode>(stored.mode, READER_MODE_VALUES);
  if (mode) out.mode = mode;

  const notesObj = asObject(stored.notes);
  if (notesObj) out.notes = asStringRecord(notesObj);

  return out;
}

function applyPresentation(s: ReaderCore["s"]): void {
  applyReaderPresentation(s.mode, s.fontSize, s.arabicFont, s.translationSize, s.translationFamily);
}

function applyPersisted(s: ReaderCore["s"], p: Partial<Persisted>): void {
  if (p.current !== undefined) s.current = p.current;
  if (p.fontSize !== undefined) s.fontSize = p.fontSize;
  if (p.arabicFont !== undefined) s.arabicFont = p.arabicFont;
  if (p.arabicScript !== undefined && isScriptEnabled(p.arabicScript, clientQuranEnvironment())) {
    s.arabicScript = p.arabicScript;
  }
  if (p.translationSize !== undefined) s.translationSize = p.translationSize;
  if (p.translationFamily !== undefined) s.translationFamily = p.translationFamily;
  if (p.mode !== undefined) s.mode = p.mode;
}

export interface ReaderPersistence {
  hydrate(modeOverride?: ReaderMode): void;
  writeNow(): void;
  scheduleNoteWrite(): void;
  flushNoteWrite(): void;
  syncNotesOwner(): void;
  readonly hydrated: boolean;
  dispose(): void;
}

function writeCoreBlob(core: ReaderCore): void {
  const { v, current, fontSize, arabicFont, arabicScript, translationSize, translationFamily, mode } = core.s;
  writeJSON(STORAGE_KEY, {
    v,
    current,
    fontSize,
    arabicFont,
    arabicScript,
    translationSize,
    translationFamily,
    mode,
  });
}

function mergePreAuthNotes(
  core: ReaderCore,
  preAuth: Record<VerseKey, string>,
  preAuthMeta: Record<VerseKey, NoteMeta>,
): boolean {
  if (Object.keys(preAuth).length === 0) return false;
  for (const [k, v] of Object.entries(preAuth)) {
    core.s.notes[k] = v;
    const meta = preAuthMeta[k];
    if (meta !== undefined) core.s.noteMeta[k] = meta;
  }
  return true;
}

function resolveNotesOwner(auth: NotesOwnerSource): string {
  if (auth.status === "authenticated" && auth.user !== null) return String(auth.user.id);
  const hint = auth.status === "unknown" ? auth.sessionHint : null;
  if (hint === null) return LOCAL_NOTES_OWNER;
  return hint.userId === null ? PENDING_NOTES_OWNER : String(hint.userId);
}

function mergeNotes(held: NotesEnvelope | undefined, typed: NotesEnvelope): NotesEnvelope {
  const notes: NotesEnvelope["notes"] = { ...held?.notes };
  const meta: NotesEnvelope["meta"] = { ...held?.meta };
  for (const key of Object.keys(typed.notes)) {
    const text = typed.notes[key];
    const typedMeta = typed.meta[key];
    if (text === undefined || (meta[key]?.updatedAt ?? 0) > (typedMeta?.updatedAt ?? 0)) continue;
    notes[key] = text;
    if (typedMeta !== undefined) meta[key] = typedMeta;
  }
  return { v: NOTES_SCHEMA_VERSION, notes, meta };
}

function settlePendingNotes(owner: string, nonce: string | null): void {
  const pendingKey = notesKeyFor(PENDING_NOTES_OWNER);
  const raw = asObject(readJSON(pendingKey));
  const pending = decodeNotes(raw);
  if (pending === undefined) return;
  const sameSession = (asString(raw?.nonce) ?? nonce) === nonce;
  if (owner === PENDING_NOTES_OWNER && sameSession) return;
  const target = notesKeyFor(sameSession ? owner : LOCAL_NOTES_OWNER);
  if (tryWriteJSON(target, mergeNotes(decodeNotes(readJSON(target)), pending))) removeJSON(pendingKey);
  else noteWriteFailed?.();
}

function seedLegacyNotesIfEligible(
  core: ReaderCore,
  key: string,
  legacy: Record<VerseKey, string> | undefined,
): boolean {
  if (legacy === undefined || Object.keys(legacy).length === 0 || readRaw("local", LEGACY_NOTES_SEEDED_KEY) !== null) {
    return false;
  }
  core.s.notes = { ...legacy };
  core.s.noteMeta = {};
  if (tryWriteJSON(key, { v: NOTES_SCHEMA_VERSION, notes: core.s.notes, meta: core.s.noteMeta })) {
    writeRaw("local", LEGACY_NOTES_SEEDED_KEY, "1");
  } else noteWriteFailed?.();
  return true;
}

function listenForSizes(core: ReaderCore): () => void {
  const onSizes = (event: Event): void => {
    applyPersisted(core.s, decodeReader((event as CustomEvent<unknown>).detail));
    applyPresentation(core.s);
    writeCoreBlob(core);
  };
  window.addEventListener(SIZES_EVENT, onSizes);
  return () => window.removeEventListener(SIZES_EVENT, onSizes);
}

function bindPersistenceListeners(core: ReaderCore, onNotesFlush: () => void): Array<() => void> {
  return [
    listenForSizes(core),
    onStorageKey(STORAGE_KEY, () => {
      applyPersisted(core.s, decodeReader(readJSON(STORAGE_KEY)));
      applyPresentation(core.s);
    }),
    onPageHide(onNotesFlush),
  ];
}

function writeOwnerNotes(core: ReaderCore, owner: string | null, nonce: string | null): void {
  if (owner === null) return;
  const landed = tryWriteJSON(notesKeyFor(owner), {
    v: NOTES_SCHEMA_VERSION,
    notes: core.s.notes,
    meta: core.s.noteMeta,
    ...(owner === PENDING_NOTES_OWNER && { nonce }),
  });
  if (!landed) noteWriteFailed?.();
}

function loadOwnerNotes(
  core: ReaderCore,
  owner: string,
  legacy: Record<VerseKey, string> | undefined,
  listen: (owner: string) => void,
): void {
  const key = notesKeyFor(owner);
  const envelope = decodeNotes(readJSON(key));
  if (envelope) {
    core.s.notes = envelope.notes;
    core.s.noteMeta = envelope.meta;
    listen(owner);
    return;
  }
  if (!seedLegacyNotesIfEligible(core, key, legacy)) {
    core.s.notes = {};
    core.s.noteMeta = {};
  }
  listen(owner);
}

export function createReaderPersistence(core: ReaderCore, auth: NotesOwnerSource = authState): ReaderPersistence {
  const noteWriter = trailingDebounce(() => writeOwnerNotes(core, notesOwner, pendingNonce), NOTE_PERSIST_DEBOUNCE_MS);
  let hydrated = false;
  let dirty = false;
  let teardowns: Array<() => void> = [];
  let notesOwner: string | null = null;
  let pendingNonce: string | null = null;
  let legacyNotes: Record<VerseKey, string> | undefined;
  let notesListener: (() => void) | null = null;

  function listenForNotes(owner: string): void {
    notesListener?.();
    notesListener = onStorageKey(notesKeyFor(owner), () => {
      if (notesOwner === null) return;
      const envelope = decodeNotes(readJSON(notesKeyFor(notesOwner)));
      if (envelope) {
        core.s.notes = envelope.notes;
        core.s.noteMeta = envelope.meta;
      }
    });
  }

  function syncNotesOwner(): void {
    if (!hydrated) return;
    const next = resolveNotesOwner(auth);
    if (next === notesOwner) return;
    const previous = notesOwner;
    const preAuth = { ...core.s.notes };
    const preAuthMeta = { ...core.s.noteMeta };
    if (previous !== null) writeOwnerNotes(core, previous, pendingNonce);
    noteWriter.cancel();
    const nonce = auth.sessionHint?.nonce ?? null;
    settlePendingNotes(next, nonce);
    notesOwner = next;
    pendingNonce = nonce;
    const inherits = previous === null || previous === PENDING_NOTES_OWNER;
    loadOwnerNotes(core, next, inherits ? legacyNotes : undefined, listenForNotes);
    if (previous === null && mergePreAuthNotes(core, preAuth, preAuthMeta)) writeOwnerNotes(core, next, nonce);
  }

  function writeBlob(): void {
    if (!hydrated) {
      dirty = true;
      return;
    }
    writeCoreBlob(core);
  }

  return {
    get hydrated() {
      return hydrated;
    },
    hydrate(modeOverride?: ReaderMode) {
      if (hydrated) return;
      hydrated = true;
      const stored = decodeReader(readJSON(STORAGE_KEY));
      legacyNotes = stored.notes;
      if (dirty) stored.current = undefined;
      applyPersisted(core.s, stored);
      const adoptedMode = modeOverride && modeOverride !== core.s.mode ? modeOverride : null;
      if (adoptedMode) core.s.mode = adoptedMode;
      applyPresentation(core.s);
      teardowns = bindPersistenceListeners(core, () => noteWriter.flush());
      syncNotesOwner();
      if (dirty || adoptedMode) {
        dirty = false;
        writeBlob();
      }
    },
    writeNow() {
      syncNotesOwner();
      noteWriter.flush();
      writeBlob();
    },
    scheduleNoteWrite() {
      noteWriter.schedule();
    },
    flushNoteWrite() {
      noteWriter.flush();
    },
    syncNotesOwner,
    dispose() {
      noteWriter.flush();
      notesListener?.();
      notesListener = null;
      for (const teardown of teardowns) teardown();
      teardowns = [];
    },
  };
}
