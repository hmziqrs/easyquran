import { colorScheme, platform, setColorScheme, signal } from "nsh";
import { EqMeta } from "eq-native";
import {
  defineTheme,
  isDark,
  selectTheme,
  type AppTheme,
  type CorePalette,
  type DeepPartial,
  type MaterialSpec,
  type Mode,
  type SurfaceRole,
  type SurfaceSpec,
} from "shadcn-nsh/theme";
import { nativeTheme } from "shadcn-nsh/themes/native";

export type PaletteId = "sacred" | "ink" | "sepia" | "sapphire";
export type ModePreference = Mode | "system";

type Vars = Record<string, string>;

export interface PaletteInfo {
  readonly id: PaletteId;
  readonly label: string;
  readonly swatch: { readonly light: string; readonly dark: string };
}

export interface AppearanceChoice {
  readonly palette?: PaletteId;
  readonly mode?: ModePreference;
}

export const PALETTE_IDS: readonly PaletteId[] = ["sacred", "ink", "sepia", "sapphire"];
export const DEFAULT_PALETTE: PaletteId = "sacred";
export const DEFAULT_MODE: ModePreference = "system";
export const MODE_PREFERENCES: readonly ModePreference[] = ["light", "dark", "system"];

const PALETTE_LABELS: Record<PaletteId, string> = {
  sacred: "Sacred",
  ink: "Ink",
  sepia: "Sepia",
  sapphire: "Sapphire",
};

export const glassGround = platform.os === "macos";
export const GROUND_MATERIAL = "sidebar";

const GLASS_GROUND: MaterialSpec = {
  preset: "vibrancy/regular",
  native: { macos: { material: "sidebar", blending: "behindWindow", state: "followsWindowActiveState" } },
};

const GLASS_SURFACES: DeepPartial<Record<SurfaceRole, SurfaceSpec>> = {
  chrome: { material: GLASS_GROUND, border: "line" },
};

const VAR_REF = /var\(--([a-z0-9-]+)\)/g;
const MAX_VAR_DEPTH = 8;

function record(value: unknown): Record<string, unknown> | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return null;
  return value as Record<string, unknown>;
}

function vars(value: unknown): Vars {
  const out: Vars = {};
  const source = record(value);
  if (!source) return out;
  for (const [key, entry] of Object.entries(source)) {
    if (typeof entry === "string") out[key] = entry;
  }
  return out;
}

export function isPaletteId(value: unknown): value is PaletteId {
  return typeof value === "string" && (PALETTE_IDS as readonly string[]).includes(value);
}

export function isModePreference(value: unknown): value is ModePreference {
  return typeof value === "string" && (MODE_PREFERENCES as readonly string[]).includes(value);
}

let baseVars: { theme: Vars; light: Vars; dark: Vars } | null = null;
let macosVars: { light: Vars; dark: Vars } | null = null;
let paletteJson: Record<string, unknown> | null = null;

function eqBase(): { theme: Vars; light: Vars; dark: Vars } {
  if (baseVars) return baseVars;
  const css = record(record(EqMeta.theme())?.cssVars);
  baseVars = { theme: vars(css?.theme), light: vars(css?.light), dark: vars(css?.dark) };
  return baseVars;
}

function eqMacos(): { light: Vars; dark: Vars } {
  if (macosVars) return macosVars;
  const json = record(EqMeta.macosTheme());
  macosVars = { light: vars(json?.light), dark: vars(json?.dark) };
  return macosVars;
}

function eqPalettes(): Record<string, unknown> {
  if (paletteJson) return paletteJson;
  paletteJson = record(EqMeta.palettes()) ?? {};
  return paletteJson;
}

function paletteVars(id: PaletteId, mode: Mode): Vars {
  return vars(record(eqPalettes()[id])?.[mode]);
}

function resolveVars(source: Vars): Vars {
  const lookup = (key: string, depth: number): string => {
    const raw = source[key];
    if (raw === undefined) return "";
    if (depth >= MAX_VAR_DEPTH) return raw;
    return raw.replace(VAR_REF, (_match, ref: string) => lookup(ref, depth + 1));
  };
  const out: Vars = {};
  for (const key of Object.keys(source)) out[key] = lookup(key, 0);
  return out;
}

export function easyQuranVars(id: PaletteId, mode: Mode): Vars {
  const ground = glassGround ? eqMacos()[mode] : {};
  return resolveVars({ ...eqBase()[mode], ...paletteVars(id, mode), ...ground });
}

function pick(source: Vars, key: string, fallback: string): string {
  const value = source[key];
  if (value === undefined || value === "") return fallback;
  return value;
}

function corePalette(v: Vars): CorePalette {
  const fg = pick(v, "foreground", "oklch(0.2 0 0)");
  const bg = pick(v, "background", "oklch(1 0 0)");
  const border = pick(v, "border", fg);
  return {
    background: bg,
    card: pick(v, "card", bg),
    popover: pick(v, "popover", bg),
    muted: pick(v, "muted", bg),
    foreground: fg,
    "muted-foreground": pick(v, "muted-foreground", fg),
    primary: pick(v, "primary", fg),
    "primary-foreground": pick(v, "primary-foreground", bg),
    secondary: pick(v, "secondary", bg),
    accent: pick(v, "accent", bg),
    border,
    line: pick(v, "reader-divider", border),
    input: pick(v, "input", border),
    ring: pick(v, "ring", fg),
    info: pick(v, "info", fg),
    success: pick(v, "success", fg),
    warning: pick(v, "warning", fg),
    destructive: pick(v, "destructive", fg),
    "card-foreground": pick(v, "card-foreground", fg),
    "popover-foreground": pick(v, "popover-foreground", fg),
    "secondary-foreground": pick(v, "secondary-foreground", fg),
    "accent-foreground": pick(v, "accent-foreground", fg),
    "destructive-foreground": pick(v, "destructive-foreground", bg),
    "info-foreground": pick(v, "info-foreground", bg),
    "success-foreground": pick(v, "success-foreground", bg),
    "warning-foreground": pick(v, "warning-foreground", bg),
  };
}

function withEasyQuranVars(app: AppTheme, light: Vars, dark: Vars): AppTheme {
  const compiled = app.theme.cssVars;
  return {
    ...app,
    theme: {
      name: app.theme.name,
      cssVars: {
        theme: { ...eqBase().theme, ...compiled.theme },
        light: { ...light, ...compiled.light },
        dark: { ...dark, ...compiled.dark },
      },
    },
  };
}

function buildTheme(id: PaletteId): AppTheme {
  const light = easyQuranVars(id, "light");
  const dark = easyQuranVars(id, "dark");
  const app = defineTheme({
    id: `easyquran-${id}`,
    label: `EasyQuran ${PALETTE_LABELS[id]}`,
    extends: nativeTheme().spec,
    tokens: { light: corePalette(light), dark: corePalette(dark) },
    surfaces: glassGround ? GLASS_SURFACES : undefined,
  });
  return withEasyQuranVars(app, light, dark);
}

const built = new Map<PaletteId, AppTheme>();

export function paletteTheme(id: PaletteId): AppTheme {
  const cached = built.get(id);
  if (cached) return cached;
  const theme = buildTheme(id);
  built.set(id, theme);
  return theme;
}

export function paletteIds(): PaletteId[] {
  const shipped = new Set(EqMeta.paletteIds());
  return PALETTE_IDS.filter((id) => shipped.has(id));
}

export function palettes(): PaletteInfo[] {
  return paletteIds().map((id) => {
    const swatch = vars(record(eqPalettes()[id])?.swatch);
    return {
      id,
      label: PALETTE_LABELS[id],
      swatch: { light: pick(swatch, "light", "#000000"), dark: pick(swatch, "dark", "#ffffff") },
    };
  });
}

const paletteState = signal<PaletteId>(DEFAULT_PALETTE);
const modeState = signal<ModePreference>(DEFAULT_MODE);

export const activePalette = (): PaletteId => paletteState();
export const activeMode = (): ModePreference => modeState();

export function applyPalette(id: PaletteId): void {
  paletteState.set(id);
  selectTheme(paletteTheme(id));
}

export function applyMode(mode: ModePreference): void {
  modeState.set(mode);
  setColorScheme(mode);
}

export function applyAppearance(choice: AppearanceChoice = {}): void {
  applyPalette(choice.palette ?? paletteState());
  applyMode(choice.mode ?? modeState());
}

export function paletteSwatch(id: PaletteId): string {
  const info = palettes().find((p) => p.id === id);
  if (!info) return "#000000";
  return isDark() ? info.swatch.dark : info.swatch.light;
}

export { colorScheme, isDark };
