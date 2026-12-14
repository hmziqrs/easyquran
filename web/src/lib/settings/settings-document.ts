import {
  ARABIC_FONT_IDS,
  DEFAULT_ARABIC_FONT,
  type ArabicFontId,
  type TranslationFamily,
} from "#lib/config/reader-fonts.js";
import { ACCENTS, DEFAULTS, SURFACES, type ThemeMode } from "#lib/config/site.js";
import { QURAN_SOURCE_IDS, type QuranSourceId } from "#lib/data/quran-types.js";
import { clientQuranEnvironment } from "#lib/quran/client-environment.js";
import { isScriptEnabled } from "#lib/quran/script-availability.js";
import { asLiteral, asNumber, asObject, asString } from "#lib/storage/index.js";
import {
  consent,
  decodeConsent,
  type ConsentFlags,
  type ConsentPatch,
} from "#lib/stores/consent.svelte.js";
import { prefs, type Prefs } from "#lib/stores/prefs.svelte.js";
import {
  ARABIC_FONT_MAX,
  ARABIC_FONT_MIN,
  READER_DEFAULTS,
  READER_MODE_VALUES,
  TRANSLATION_FAMILY_VALUES,
  TRANSLATION_FONT_MAX,
  TRANSLATION_FONT_MIN,
  type ReaderMode,
} from "#lib/stores/reader-core.svelte.js";
import { applyReaderPresentation } from "#lib/stores/reader-presentation.js";
import { reader } from "#lib/stores/reader.svelte.js";
import type { CustomSeeds } from "#lib/theme/derive.js";

export const SETTINGS_DOC_VERSION = 1;

export interface SettingsReadingDoc {
  fontSize: number;
  mode: ReaderMode;
  arabicFont: ArabicFontId;
  arabicScript: QuranSourceId;
  translationSize: number;
  translationFamily: TranslationFamily;
}

export interface SettingsDoc {
  v: number;
  appearance: Prefs;
  reading: SettingsReadingDoc;
  privacy: ConsentFlags;
  // eslint-disable-next-line anti-slop/no-unsafe-dictionary-type -- reserved is the forward-compat keyspace: opaque passthrough values by design (unknown fields must survive decode untouched for future doc versions)
  reserved?: Readonly<Record<string, unknown>>;
}

export interface SettingsPrefsPort {
  readonly current: Readonly<Prefs>;
  set(patch: Partial<Prefs>): void;
  apply(): void;
}

export interface SettingsConsentPort {
  readonly current: Readonly<ConsentFlags>;
  set(patch: ConsentPatch): void;
}

export interface SettingsReaderPort {
  readonly mode: ReaderMode;
  readonly arabicFont: ArabicFontId;
  readonly arabicScript: QuranSourceId;
  readonly translationFamily: TranslationFamily;
  readonly arabicSizePx: string;
  readonly translationSizePx: string;
  setMode(mode: ReaderMode): void;
  setArabicFont(id: ArabicFontId): void;
  setArabicScript(id: QuranSourceId): void;
  setTranslationFamily(family: TranslationFamily): void;
  bigger(): void;
  smaller(): void;
  growTranslation(): void;
  shrinkTranslation(): void;
  setFontSize?(px: number): void;
  setTranslationSize?(px: number): void;
}

export interface SettingsDocStores {
  readonly prefs: SettingsPrefsPort;
  readonly consent: SettingsConsentPort;
  readonly reader: SettingsReaderPort;
}

const KNOWN_DOC_KEYS = new Set(["v", "appearance", "reading", "privacy"]);
const HEX_COLOR = /^#[0-9a-f]{6}$/i;
const SEED_KEYS = ["bg", "accent", "pop"] as const;
const STEP_LIMIT = 64;

// eslint-disable-next-line anti-slop/no-unknown-parameters -- raw is the untyped persisted JSON boundary; this function is the parser (asObject + per-seed hex validation)
function decodeCustom(raw: unknown): CustomSeeds {
  const out: CustomSeeds = {};
  const stored = asObject(raw);
  if (!stored) return out;
  for (const key of SEED_KEYS) {
    const value = asString(stored[key]);
    if (value !== undefined && HEX_COLOR.test(value)) out[key] = value;
  }
  return out;
}

// eslint-disable-next-line anti-slop/no-unknown-parameters -- raw is the untyped persisted JSON boundary; this function is the parser (asObject + allowlist validation)
function decodeAppearance(raw: unknown): Prefs {
  const fallback: Prefs = { ...DEFAULTS, instantResume: false, custom: {} };
  const stored = asObject(raw);
  if (!stored) return fallback;
  const surface = asString(stored.surface);
  const accent = asString(stored.accent);
  return {
    theme: asLiteral<ThemeMode>(stored.theme, ["dark", "light"]) ?? fallback.theme,
    surface: SURFACES.find((s) => s.id === surface)?.id ?? fallback.surface,
    accent: ACCENTS.find((a) => a.id === accent)?.id ?? fallback.accent,
    custom: decodeCustom(stored.custom),
    instantResume: stored.instantResume === true,
  };
}

// eslint-disable-next-line anti-slop/no-unknown-parameters -- raw is the untyped persisted JSON boundary; this function is the parser (asObject + bounds/allowlist validation)
function decodeReading(raw: unknown): SettingsReadingDoc {
  const fallback: SettingsReadingDoc = {
    fontSize: READER_DEFAULTS.fontSize,
    mode: READER_DEFAULTS.mode,
    arabicFont: DEFAULT_ARABIC_FONT,
    arabicScript: READER_DEFAULTS.arabicScript,
    translationSize: READER_DEFAULTS.translationSize,
    translationFamily: READER_DEFAULTS.translationFamily,
  };
  const stored = asObject(raw);
  if (!stored) return fallback;
  return {
    fontSize: asNumber(stored.fontSize, ARABIC_FONT_MIN, ARABIC_FONT_MAX) ?? fallback.fontSize,
    mode: asLiteral<ReaderMode>(stored.mode, READER_MODE_VALUES) ?? fallback.mode,
    arabicFont: asLiteral<ArabicFontId>(stored.arabicFont, ARABIC_FONT_IDS) ?? fallback.arabicFont,
    arabicScript:
      asLiteral<QuranSourceId>(stored.arabicScript, QURAN_SOURCE_IDS) ?? fallback.arabicScript,
    translationSize:
      asNumber(stored.translationSize, TRANSLATION_FONT_MIN, TRANSLATION_FONT_MAX) ??
      fallback.translationSize,
    translationFamily:
      asLiteral<TranslationFamily>(stored.translationFamily, TRANSLATION_FAMILY_VALUES) ??
      fallback.translationFamily,
  };
}

// eslint-disable-next-line anti-slop/no-unknown-parameters -- raw is the untyped persisted JSON boundary; this function is the parser (asObject + per-section decoders)
export function decodeSettingsDoc(raw: unknown): SettingsDoc | null {
  const stored = asObject(raw);
  if (!stored) return null;
  // eslint-disable-next-line anti-slop/no-unsafe-dictionary-type -- reserved is the forward-compat keyspace: opaque passthrough values by design (unknown fields must survive decode untouched)
  const reserved: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(stored)) {
    if (!KNOWN_DOC_KEYS.has(key)) reserved[key] = value;
  }
  const doc: SettingsDoc = {
    v: asNumber(stored.v, 1, Number.POSITIVE_INFINITY) ?? SETTINGS_DOC_VERSION,
    appearance: decodeAppearance(stored.appearance),
    reading: decodeReading(stored.reading),
    privacy: decodeConsent(stored.privacy),
  };
  if (Object.keys(reserved).length > 0) doc.reserved = reserved;
  return doc;
}

export function toSettingsDoc(stores: SettingsDocStores = { prefs, consent, reader }): SettingsDoc {
  const appearance = stores.prefs.current;
  return {
    v: SETTINGS_DOC_VERSION,
    appearance: { ...appearance, custom: { ...appearance.custom } },
    reading: {
      fontSize: Number.parseFloat(stores.reader.arabicSizePx),
      mode: stores.reader.mode,
      arabicFont: stores.reader.arabicFont,
      arabicScript: stores.reader.arabicScript,
      translationSize: Number.parseFloat(stores.reader.translationSizePx),
      translationFamily: stores.reader.translationFamily,
    },
    privacy: { ...stores.consent.current },
  };
}

function stepTo(target: number, current: () => number, up: () => void, down: () => void): void {
  let previous = current();
  for (let i = 0; i < STEP_LIMIT; i += 1) {
    if (previous === target) return;
    const distance = Math.abs(previous - target);
    if (previous < target) up();
    else down();
    const next = current();
    if (next === previous) return;
    if (Math.abs(next - target) >= distance) {
      if (previous < target) down();
      else up();
      return;
    }
    previous = next;
  }
}

function applyFontSize(store: SettingsReaderPort, target: number): void {
  if (store.setFontSize) {
    store.setFontSize(target);
    return;
  }
  stepTo(
    target,
    () => Number.parseFloat(store.arabicSizePx),
    () => store.bigger(),
    () => store.smaller(),
  );
}

function applyTranslationSize(store: SettingsReaderPort, target: number): void {
  if (store.setTranslationSize) {
    store.setTranslationSize(target);
    return;
  }
  stepTo(
    target,
    () => Number.parseFloat(store.translationSizePx),
    () => store.growTranslation(),
    () => store.shrinkTranslation(),
  );
}

function applyArabicScript(store: SettingsReaderPort, sourceId: QuranSourceId): void {
  if (!isScriptEnabled(sourceId, clientQuranEnvironment())) return;
  store.setArabicScript(sourceId);
}

/** Apply a file the user imported. An import can never turn advertising on, whatever it claims. */
export function applySettingsDoc(
  doc: SettingsDoc,
  stores: SettingsDocStores = { prefs, consent, reader },
): void {
  stores.consent.set({ advertising: false });
  applySyncedSettings(doc, stores);
}

/** Apply appearance and reading values. Consent flags stay on this device. */
export function applySyncedSettings(
  doc: SettingsDoc,
  stores: SettingsDocStores = { prefs, consent, reader },
): void {
  stores.prefs.set({ ...doc.appearance, custom: { ...doc.appearance.custom } });
  stores.reader.setMode(doc.reading.mode);
  stores.reader.setArabicFont(doc.reading.arabicFont);
  applyArabicScript(stores.reader, doc.reading.arabicScript);
  // Fan the family out before the final presentation pass below reads it back.
  stores.reader.setTranslationFamily(doc.reading.translationFamily);
  applyFontSize(stores.reader, doc.reading.fontSize);
  applyTranslationSize(stores.reader, doc.reading.translationSize);
  stores.prefs.apply();
  applyReaderPresentation(
    stores.reader.mode,
    Number.parseFloat(stores.reader.arabicSizePx),
    stores.reader.arabicFont,
    Number.parseFloat(stores.reader.translationSizePx),
    stores.reader.translationFamily,
  );
}
