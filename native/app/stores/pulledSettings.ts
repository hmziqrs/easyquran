import { EqQuran } from "eq-native";

import {
  ARABIC_SIZE,
  loadPrefs,
  setMode,
  TRANSLATION_FONTS,
  TRANSLATION_SIZE,
  updatePrefs,
  type SettingsPrefs,
} from "../features/settings/prefs";
import { asRecord, num, str, type Json } from "../features/settings/shape";

const FONT_BY_WEB_ID: Record<string, string> = {
  amiri: "amiri",
  "digitalkhatt-indopak": "digitalkhatt_indopak",
  "kfgqpc-hafs": "hafs",
  "kfgqpc-taha-v1": "taha_v1",
  "kfgqpc-taha-v1-bold": "taha_v1_bold",
  "noto-naskh-arabic": "noto",
  "scheherazade-new": "scheherazade",
};

function sized(values: Json, key: string, range: { min: number; max: number }): number | null {
  const value = num(values, key);
  if (value === null) return null;
  return Math.min(range.max, Math.max(range.min, value));
}

function prefsPatch(values: Json): Partial<SettingsPrefs> {
  const patch: Partial<SettingsPrefs> = {};
  const arabicSize = sized(values, "settings.reading.fontSize", ARABIC_SIZE);
  if (arabicSize !== null) patch.arabicSize = arabicSize;
  const translationSize = sized(values, "settings.reading.translationSize", TRANSLATION_SIZE);
  if (translationSize !== null) patch.translationSize = translationSize;
  const arabicFont = FONT_BY_WEB_ID[str(values, "settings.reading.arabicFont") ?? ""];
  if (arabicFont !== undefined) patch.arabicFont = arabicFont;
  const script = str(values, "settings.reading.arabicScript");
  if (script !== null && EqQuran.enabledScripts().includes(script)) patch.script = script;
  const family = str(values, "settings.reading.translationFamily");
  if (family !== null && TRANSLATION_FONTS.includes(family)) patch.translationFont = family;
  const instant = values["settings.appearance.instantResume"];
  if (typeof instant === "boolean") patch.instantResume = instant;
  return patch;
}

export async function applyPulledSettings(settings: unknown): Promise<void> {
  const values = asRecord(settings);
  if (values === null) return;
  await loadPrefs();
  updatePrefs(prefsPatch(values));
  const theme = values["settings.appearance.theme"];
  if (theme === "dark" || theme === "light") setMode(theme);
}
