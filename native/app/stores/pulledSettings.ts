import { EqQuran } from "eq-native";

import {
  ARABIC_SIZE,
  loadPrefs,
  prefs,
  TRANSLATION_FONTS,
  TRANSLATION_SIZE,
  updatePrefs,
  type SettingsPrefs,
} from "../features/settings/prefs";
import { asRecord, num, str, type Json } from "../features/settings/shape";
import { FONT_BY_WEB_ID, WEB_ARABIC_SIZE_MIN } from "../features/settings/webSettings";
import { applyMode, applyPalette, isModePreference, isPaletteId, type ModePreference } from "../theme";

function sized(values: Json, key: string, range: { min: number; max: number }): number | null {
  const value = num(values, key);
  if (value === null) return null;
  return Math.min(range.max, Math.max(range.min, value));
}

function pulledMode(values: Json): ModePreference | null {
  const mode = values["settings.appearance.mode"];
  const theme = values["settings.appearance.theme"];
  if (mode !== "system" && (theme === "dark" || theme === "light")) return theme;
  return isModePreference(mode) ? mode : null;
}

function pulledArabicSize(values: Json): number | null {
  const size = sized(values, "settings.reading.fontSize", ARABIC_SIZE);
  // why: the account holds the web's minimum for any smaller size chosen on this phone.
  if (size === WEB_ARABIC_SIZE_MIN && prefs().arabicSize < WEB_ARABIC_SIZE_MIN) return null;
  return size;
}

function prefsPatch(values: Json): Partial<SettingsPrefs> {
  const patch: Partial<SettingsPrefs> = {};
  const arabicSize = pulledArabicSize(values);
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
  const palette = values["settings.appearance.palette"];
  if (isPaletteId(palette)) patch.palette = palette;
  const mode = pulledMode(values);
  if (mode !== null) patch.mode = mode;
  return patch;
}

export async function applyPulledSettings(settings: unknown): Promise<void> {
  const values = asRecord(settings);
  if (values === null) return;
  await loadPrefs();
  const patch = prefsPatch(values);
  updatePrefs(patch);
  if (patch.palette !== undefined) applyPalette(patch.palette);
  if (patch.mode !== undefined) applyMode(patch.mode);
}
