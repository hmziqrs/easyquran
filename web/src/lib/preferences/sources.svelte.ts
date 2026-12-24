import { isEqual } from "es-toolkit";

import { goals, GOALS_KEY } from "#lib/goals/store.svelte.js";
import { decodeHomeLayout, homeLayout } from "#lib/home/layout.svelte.js";
import { applySyncedSettings, toSettingsDoc, type SettingsDoc } from "#lib/settings/settings-document.js";
import { asObject, type JsonValue } from "#lib/storage/decoders.js";
import { onStorageKey, readJSON } from "#lib/storage/safe-storage.js";
import { DEFAULT_AUDIO_PLAYER, loadDefaults } from "#lib/stores/prefs.svelte.js";
import { READER_DEFAULTS } from "#lib/stores/reader-core.svelte.js";
import { reader } from "#lib/stores/reader.svelte.js";

import { preferences, type PreferenceSource } from "./store.svelte";

const SETTINGS_PREFIX = "settings.";
const LAYOUT_KEY = "home.layout";
const LAYOUT_STORAGE_KEY = "easyquran.home";
const THEME_KEY = `${SETTINGS_PREFIX}appearance.theme`;

function plain(value: unknown): JsonValue {
  return JSON.parse(JSON.stringify(value)) as JsonValue;
}

function settingsEntries(doc: Pick<SettingsDoc, "appearance" | "reading">): Map<string, JsonValue> {
  return new Map([
    ...Object.entries(doc.appearance).map(([k, v]) => [`${SETTINGS_PREFIX}appearance.${k}`, plain(v)] as const),
    ...Object.entries(doc.reading).map(([k, v]) => [`${SETTINGS_PREFIX}reading.${k}`, plain(v)] as const),
  ]);
}

export const settingsSource: PreferenceSource = {
  read() {
    const doc = toSettingsDoc();
    const entries = settingsEntries(doc);
    if (doc.appearance.mode === "system") entries.delete(THEME_KEY);
    return entries;
  },
  defaults() {
    const { fontSize, mode, arabicFont, arabicScript, translationSize, translationFamily } = READER_DEFAULTS;
    return settingsEntries({
      appearance: { ...loadDefaults(), audioPlayer: DEFAULT_AUDIO_PLAYER },
      reading: { fontSize, mode, arabicFont, arabicScript, translationSize, translationFamily },
    });
  },
  apply(values) {
    const relevant = [...values.keys()].some((key) => key.startsWith(SETTINGS_PREFIX));
    if (!relevant) return;
    const doc = JSON.parse(JSON.stringify(toSettingsDoc())) as SettingsDoc &
      Record<"appearance" | "reading", Record<string, JsonValue>>;
    for (const [key, value] of values) {
      if (!key.startsWith(SETTINGS_PREFIX)) continue;
      const [section, field] = key.slice(SETTINGS_PREFIX.length).split(".");
      if (section !== "appearance" && section !== "reading") continue;
      if (field !== undefined) doc[section][field] = value;
    }
    const theme = values.get(THEME_KEY);
    if ((theme === "light" || theme === "dark") && doc.appearance.mode !== "system") doc.appearance.mode = theme;
    applySyncedSettings(doc);
  },
};

export const layoutSource: PreferenceSource = {
  read() {
    return new Map([[LAYOUT_KEY, plain({ widgets: homeLayout.entries })]]);
  },
  defaults() {
    return new Map([[LAYOUT_KEY, plain({ widgets: decodeHomeLayout(null).widgets })]]);
  },
  apply(values) {
    const value = values.get(LAYOUT_KEY);
    if (value !== undefined) homeLayout.replace(value);
  },
};

export const goalsSource: PreferenceSource = {
  signedInOnly: true,
  read() {
    return new Map([[GOALS_KEY, plain({ goals: goals.entries })]]);
  },
  defaults() {
    return new Map([[GOALS_KEY, plain({ goals: [] })]]);
  },
  apply(values) {
    const value = values.get(GOALS_KEY);
    if (value !== undefined) goals.replace(value);
  },
};

function adoptStoredLayout(): void {
  const stored = asObject(readJSON(LAYOUT_STORAGE_KEY));
  if (stored === undefined) return;
  const next = decodeHomeLayout(stored);
  if (next.v !== stored.v || isEqual(next.widgets, homeLayout.entries)) return;
  homeLayout.replace(stored);
}

export function startPreferenceSync(): () => void {
  preferences.addSource(settingsSource);
  preferences.addSource(layoutSource);
  preferences.addSource(goalsSource);
  reader.hydrate();
  homeLayout.hydrate();
  preferences.hydrate();
  const stopLayoutTabs = onStorageKey(LAYOUT_STORAGE_KEY, adoptStoredLayout);
  const stopCapture = $effect.root(() => {
    $effect(() => {
      settingsSource.read();
      layoutSource.read();
      goalsSource.read();
      preferences.noteChanged();
    });
  });
  return () => {
    stopLayoutTabs();
    stopCapture();
  };
}
