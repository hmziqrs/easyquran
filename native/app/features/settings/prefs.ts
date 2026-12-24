import { platform, signal, Storage, type ScreenAnimation } from "nsh";
import { EqPlatform } from "eq-native";
import {
  applyMode,
  applyPalette,
  applyThemePreset,
  applyAppearance,
  DEFAULT_MODE,
  DEFAULT_PALETTE,
  DEFAULT_THEME_PRESET,
  isModePreference,
  isPaletteId,
  isThemePresetId,
  type ModePreference,
  type PaletteId,
  type ThemePresetId,
} from "../../theme";
import { AuthStore, getSync, PlatformStore, startedSync } from "../../stores/app";
import { asRecord, describeError, flag, num, str } from "./shape";
import { webEntries } from "./webSettings";

export const ARABIC_FONTS: readonly string[] = [
  "hafs",
  "amiri",
  "scheherazade",
  "noto",
  "taha_v1",
  "taha_v1_bold",
  "digitalkhatt_indopak",
];
export const TRANSLATION_FONTS: readonly string[] = ["sans", "serif"];
export const ARABIC_SIZE = { min: 20, max: 48, step: 2, initial: 30 } as const;
export const TRANSLATION_SIZE = { min: 14, max: 26, step: 1, initial: 17 } as const;
export const DEFAULT_REMINDER_MINUTE = 20 * 60;
export const PAGE_TRANSITIONS: readonly ScreenAnimation[] = ["fade", "slide", "default", "none"];

function defaultTransition(): ScreenAnimation {
  // why: iOS keeps its native push; elsewhere a fade keeps the sidebar and tab bar still while pages change.
  if (platform.os === "ios") return "default";
  return "fade";
}

export const DEFAULT_PAGE_TRANSITION: ScreenAnimation = defaultTransition();

function isScreenAnimation(value: unknown): value is ScreenAnimation {
  return PAGE_TRANSITIONS.some((known) => known === value);
}

export interface SettingsPrefs {
  themePreset: ThemePresetId;
  palette: PaletteId;
  mode: ModePreference;
  locale: string | null;
  arabicFont: string;
  script: string | null;
  translationFont: string;
  arabicSize: number;
  translationSize: number;
  instantResume: boolean;
  reciter: string | null;
  reminderOn: boolean;
  reminderMinute: number;
  reminderZone: string | null;
  pushOn: boolean;
  pageTransition: ScreenAnimation;
}

const STORAGE_KEY = "easyquran.native.settings";
const OFFERED_KEY = "easyquran.native.settings.offered";

const DEFAULTS: SettingsPrefs = {
  themePreset: DEFAULT_THEME_PRESET,
  palette: DEFAULT_PALETTE,
  mode: DEFAULT_MODE,
  locale: null,
  arabicFont: "hafs",
  script: null,
  translationFont: "sans",
  arabicSize: ARABIC_SIZE.initial,
  translationSize: TRANSLATION_SIZE.initial,
  instantResume: false,
  reciter: null,
  reminderOn: false,
  reminderMinute: DEFAULT_REMINDER_MINUTE,
  reminderZone: null,
  pushOn: false,
  pageTransition: DEFAULT_PAGE_TRANSITION,
};

const state = signal<SettingsPrefs>(DEFAULTS);
const consentVersion = signal(0);

export function prefs(): SettingsPrefs {
  return state();
}

function within(value: number | null, min: number, max: number, fallback: number): number {
  if (value === null || value < min || value > max) return fallback;
  return value;
}

function choice(value: string | null, allowed: readonly string[], fallback: string): string {
  if (value === null || !allowed.includes(value)) return fallback;
  return value;
}

export function decodePrefs(raw: string | null): SettingsPrefs {
  if (raw === null) return DEFAULTS;
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return DEFAULTS;
  }
  const source = asRecord(parsed);
  if (source === null) return DEFAULTS;
  const themePreset = source.themePreset;
  const palette = source.palette;
  const mode = source.mode;
  const transition = source.pageTransition;
  return {
    themePreset: isThemePresetId(themePreset) ? themePreset : DEFAULTS.themePreset,
    palette: isPaletteId(palette) ? palette : DEFAULTS.palette,
    mode: isModePreference(mode) ? mode : DEFAULTS.mode,
    locale: str(source, "locale"),
    arabicFont: choice(str(source, "arabicFont"), ARABIC_FONTS, DEFAULTS.arabicFont),
    script: str(source, "script"),
    translationFont: choice(str(source, "translationFont"), TRANSLATION_FONTS, DEFAULTS.translationFont),
    arabicSize: within(num(source, "arabicSize"), ARABIC_SIZE.min, ARABIC_SIZE.max, DEFAULTS.arabicSize),
    translationSize: within(
      num(source, "translationSize"),
      TRANSLATION_SIZE.min,
      TRANSLATION_SIZE.max,
      DEFAULTS.translationSize,
    ),
    instantResume: flag(source, "instantResume"),
    reciter: str(source, "reciter"),
    reminderOn: flag(source, "reminderOn"),
    reminderMinute: within(num(source, "reminderMinute"), 0, 24 * 60 - 1, DEFAULTS.reminderMinute),
    reminderZone: str(source, "reminderZone"),
    pushOn: flag(source, "pushOn"),
    pageTransition: isScreenAnimation(transition) ? transition : DEFAULT_PAGE_TRANSITION,
  };
}

function persist(next: SettingsPrefs): void {
  Storage.setItem(STORAGE_KEY, JSON.stringify(next)).catch((error: unknown) => {
    PlatformStore.breadcrumb(`settings not saved: ${describeError(error)}`);
  });
}

export function updatePrefs(patch: Partial<SettingsPrefs>): void {
  const next = { ...state(), ...patch };
  state.set(next);
  persist(next);
}

let loading: Promise<void> | null = null;

export function loadPrefs(): Promise<void> {
  if (loading !== null) return loading;
  loading = (async () => {
    try {
      state.set(decodePrefs(await Storage.getItem(STORAGE_KEY)));
    } catch (error) {
      PlatformStore.breadcrumb(`settings not loaded: ${describeError(error)}`);
    }
    applyAppearance({ preset: state().themePreset, palette: state().palette, mode: state().mode });
  })();
  return loading;
}

function reportUnsynced(error: unknown): void {
  PlatformStore.breadcrumb(`setting not synced: ${describeError(error)}`);
}

export function changePrefs(patch: Partial<SettingsPrefs>): void {
  updatePrefs(patch);
  const sync = startedSync();
  if (sync === null) return;
  for (const [key, value] of webEntries(patch)) {
    sync.setPreference(key, value).catch(reportUnsynced);
  }
}

function changedFromDefaults(saved: SettingsPrefs): Partial<SettingsPrefs> {
  const changed = Object.entries(saved).filter(([key, value]) => DEFAULTS[key as keyof SettingsPrefs] !== value);
  return Object.fromEntries(changed) as Partial<SettingsPrefs>;
}

export async function offerSavedSettings(): Promise<void> {
  if ((await Storage.getItem(OFFERED_KEY)) !== null) return;
  await loadPrefs();
  for (const [key, value] of webEntries(changedFromDefaults(prefs()))) {
    await getSync().offerPreference(key, value);
  }
  await Storage.setItem(OFFERED_KEY, "1");
}

export function setThemePreset(preset: ThemePresetId): void {
  updatePrefs({ themePreset: preset });
  applyThemePreset(preset);
}

export function setPalette(id: PaletteId): void {
  changePrefs({ palette: id });
  applyPalette(id);
}

export function setMode(mode: ModePreference): void {
  changePrefs({ mode });
  applyMode(mode);
}

export function pageTransition(): ScreenAnimation {
  return state().pageTransition;
}

export function setPageTransition(animation: ScreenAnimation): void {
  updatePrefs({ pageTransition: animation });
}

function minorAccount(): boolean {
  return flag(asRecord(AuthStore.user()), "isMinor");
}

function authResolved(): boolean {
  const phase = str(asRecord(AuthStore.phase()), "phase");
  return phase !== null && phase !== "unknown";
}

export function analyticsOn(): boolean {
  consentVersion();
  if (minorAccount()) return false;
  return EqPlatform.analyticsConsent();
}

export function analyticsLocked(): boolean {
  if (minorAccount()) return true;
  return !analyticsOn() && !authResolved();
}

export function setAnalytics(on: boolean): void {
  if (on && analyticsLocked()) return;
  EqPlatform.setConsent(on, null);
  consentVersion.set(consentVersion() + 1);
}
