import type { PaletteId } from "../../theme";
import type { SettingsPrefs } from "./prefs";

export const FONT_BY_WEB_ID: Record<string, string> = {
  amiri: "amiri",
  "digitalkhatt-indopak": "digitalkhatt_indopak",
  "kfgqpc-hafs": "hafs",
  "kfgqpc-taha-v1": "taha_v1",
  "kfgqpc-taha-v1-bold": "taha_v1_bold",
  "noto-naskh-arabic": "noto",
  "scheherazade-new": "scheherazade",
};

export const WEB_ARABIC_SIZE_MIN = 22;

type SettingValue = string | number | boolean;

export function webFontId(font: string): string | undefined {
  return Object.keys(FONT_BY_WEB_ID).find((id) => FONT_BY_WEB_ID[id] === font);
}

function webPalette(palette: PaletteId): string {
  return palette === "default" ? "sacred" : palette;
}

export function webEntries(patch: Partial<SettingsPrefs>): [string, SettingValue][] {
  const entries: [string, SettingValue][] = [];
  const add = (field: string, value: SettingValue | null | undefined): void => {
    if (value !== null && value !== undefined) entries.push([`settings.${field}`, value]);
  };
  // why: the web clamps a smaller size and writes it back over this phone's choice.
  if (patch.arabicSize !== undefined) add("reading.fontSize", Math.max(WEB_ARABIC_SIZE_MIN, patch.arabicSize));
  add("reading.translationSize", patch.translationSize);
  if (patch.arabicFont !== undefined) add("reading.arabicFont", webFontId(patch.arabicFont));
  add("reading.arabicScript", patch.script);
  add("reading.translationFamily", patch.translationFont);
  add("appearance.instantResume", patch.instantResume);
  if (patch.palette !== undefined) add("appearance.palette", webPalette(patch.palette));
  add("appearance.mode", patch.mode);
  // why: a theme taken from a matched system would let two devices rewrite each other.
  if (patch.mode !== "system") add("appearance.theme", patch.mode);
  return entries;
}
