import { colorScheme, platform, setColorScheme, signal } from "nsh";
import { EqMeta } from "eq-native";
import {
  defineTheme,
  isDark,
  selectTheme,
  type AppTheme,
  type CorePalette,
  type MaterialSpec,
  type Mode,
  type RoleSurfaceSpec,
  type SurfaceRole,
  type ThemeSpec,
} from "shadcn-nsh/theme";
import { apple, material, nshGallery, shadcn, winui } from "shadcn-nsh/themes";
import { nativeTheme } from "shadcn-nsh/themes/native";

export type PaletteId = "default" | "sacred" | "ink" | "sepia" | "sapphire";
export type ThemePresetId = "native" | "solid-glass" | "apple" | "material" | "winui" | "shadcn" | "nsh-gallery";
export type ModePreference = Mode | "system";

type Vars = Record<string, string>;

export interface PaletteInfo {
  readonly id: PaletteId;
  readonly label: string;
  readonly swatch: { readonly light: string; readonly dark: string };
}

export interface ThemePresetInfo {
  readonly id: ThemePresetId;
  readonly label: string;
  readonly note: string;
}

export interface AppearanceChoice {
  readonly preset?: ThemePresetId;
  readonly palette?: PaletteId;
  readonly mode?: ModePreference;
}

export const THEME_PRESET_IDS: readonly ThemePresetId[] = [
  "native",
  "solid-glass",
  "apple",
  "material",
  "winui",
  "shadcn",
  "nsh-gallery",
];
export const DEFAULT_THEME_PRESET: ThemePresetId = "native";
export const THEME_PRESETS: readonly ThemePresetInfo[] = [
  { id: "native", label: "Auto (Native)", note: "Apple on iOS/macOS, Material on Android, WinUI on Windows." },
  { id: "solid-glass", label: "Solid Glass", note: "Translucent glass surfaces and soft highlights." },
  { id: "apple", label: "Apple", note: "iOS & macOS proportions, hairlines and vibrancy." },
  { id: "material", label: "Material", note: "Material 3 Expressive pills, surfaces and motion." },
  { id: "winui", label: "WinUI 3", note: "Fluent acrylic/mica surfaces and crisp strokes." },
  { id: "shadcn", label: "shadcn/ui", note: "Clean neutral monochrome shadcn aesthetic." },
  { id: "nsh-gallery", label: "NSH Gallery", note: "Default NSH showcase theme." },
];

export const PALETTE_IDS: readonly PaletteId[] = ["default", "sacred", "ink", "sepia", "sapphire"];
export const DEFAULT_PALETTE: PaletteId = "default";
export const DEFAULT_MODE: ModePreference = "system";
export const MODE_PREFERENCES: readonly ModePreference[] = ["light", "dark", "system"];

const PALETTE_LABELS: Record<PaletteId, string> = {
  default: "Theme Default",
  sacred: "Sacred",
  ink: "Ink",
  sepia: "Sepia",
  sapphire: "Sapphire",
};

export const glassGround = platform.os === "macos";
export const GROUND_MATERIAL = "sidebar";

const GLASS_GROUND: MaterialSpec = { blur: "regular" };

const VAR_REF = /var\(--([a-z0-9-]+)\)/g;
const MAX_VAR_DEPTH = 8;
const OKLCH = /oklch\(\s*([\d.]+%?)\s+([\d.]+)\s+([\d.]+)\s*(?:\/\s*([\d.]+%?))?\s*\)/g;
const OPAQUE_OKLCH = /^oklch\(\s*[\d.]+%?\s+([\d.]+)\s+[\d.]+\s*\)$/;
const CAST_CHROMA = 0.04;
const LAYER_MODES = new Set(["light", "dark"]);

type LayerInk = Partial<Record<"background" | "foreground" | "border", string>>;
type Retint = (text: string, at: readonly string[]) => string;

const SURFACE_INK = new Map<string, LayerInk>([
  ["card", { background: "card", border: "border" }],
  ["chrome", { background: "background", border: "border" }],
  ["inset", { background: "muted", border: "border" }],
  ["raised", { background: "secondary", border: "border" }],
  ["overlay", { background: "popover", border: "border" }],
  ["modal", { background: "popover", border: "border" }],
  ["hint", { background: "foreground", foreground: "background", border: "foreground" }],
  ["glass", { background: "popover", border: "border" }],
]);

const FEEDBACK_INK: LayerInk = { background: "secondary", foreground: "foreground", border: "border" };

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

export function isThemePresetId(value: unknown): value is ThemePresetId {
  return typeof value === "string" && (THEME_PRESET_IDS as readonly string[]).includes(value);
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

const SOLID_GLASS_SHEEN_LIGHT = [{ y: 1, blur: 0, color: "oklch(1 0 0 / 0.65)" }];
const SOLID_GLASS_SHEEN_DARK = [{ y: 1, blur: 0, color: "oklch(1 0 0 / 0.18)" }];

const solidGlass = defineTheme({
  id: "solid-glass",
  label: "Solid Glass",
  extends: nshGallery.spec,
  tokens: {
    radius: { control: 11, container: 14, modal: 20 },
    fixed: { scrim: "oklch(0 0 0 / 0.5)" },
    light: {
      background: "oklch(0.925 0.007 265)",
      card: "oklch(0.95776 0.00577 264.532)",
      popover: "oklch(0.98192 0.00286 264.542)",
      muted: "oklch(0.3 0.02 265 / 0.07)",
      foreground: "oklch(0.16 0 0)",
      "muted-foreground": "oklch(0.47 0 0)",
      primary: "oklch(0.2 0 0)",
      "primary-foreground": "oklch(0.985 0 0)",
      secondary: "oklch(1 0 0 / 0.55)",
      accent: "oklch(0.3 0.02 265 / 0.09)",
      border: "oklch(0.3 0.02 265 / 0.13)",
      line: "var(--border)",
      input: "oklch(0.3 0.02 265 / 0.14)",
      ring: "oklch(0.2 0 0 / 0.5)",
      info: "oklch(0.56 0.16 248)",
      success: "oklch(0.58 0.15 152)",
      warning: "oklch(0.66 0.16 58)",
      destructive: "oklch(0.577 0.245 27.325)",
    },
    dark: {
      background: "oklch(0.16 0 0)",
      card: "oklch(0.23075 0 0)",
      popover: "oklch(0.21779 0 0)",
      muted: "oklch(1 0 0 / 0.07)",
      foreground: "oklch(0.985 0 0)",
      "muted-foreground": "oklch(0.72 0 0)",
      primary: "oklch(0.94 0 0)",
      "primary-foreground": "oklch(0.18 0 0)",
      secondary: "oklch(1 0 0 / 0.07)",
      accent: "oklch(1 0 0 / 0.08)",
      border: "oklch(1 0 0 / 0.11)",
      line: "var(--border)",
      input: "oklch(1 0 0 / 0.08)",
      ring: "oklch(1 0 0 / 0.4)",
      info: "oklch(0.68 0.15 250)",
      success: "oklch(0.74 0.16 152)",
      warning: "oklch(0.77 0.15 62)",
      destructive: "oklch(0.704 0.191 22.216)",
    },
    tintAlpha: { dark: 0.1 },
    tints: {
      light: { primary: "oklch(0.2 0 0 / 0.12)" },
      dark: { primary: "oklch(0.94 0 0 / 0.15)" },
    },
  },
  elevation: {
    light: {
      sm: "0 1px 2px oklch(0.25 0.03 265 / 0.06)",
      md: "0 1px 2px oklch(0.25 0.03 265 / 0.06), 0 12px 32px -14px oklch(0.3 0.06 265 / 0.28)",
      lg: "inset 0 1px 0 oklch(1 0 0 / 0.9), inset 0 -1px 0 oklch(0.38 0.03 265 / 0.16), 0 24px 60px -18px oklch(0.3 0.06 265 / 0.28), 0 6px 16px -6px oklch(0.25 0.03 265 / 0.14)",
      xl: "inset 0 1px 0 oklch(1 0 0 / 0.9), inset 0 -1px 0 oklch(0.38 0.03 265 / 0.16), 0 24px 60px -18px oklch(0.3 0.06 265 / 0.28), 0 6px 16px -6px oklch(0.25 0.03 265 / 0.14)",
      inset: "inset 0 1px 1.5px oklch(0.3 0.06 265 / 0.14), inset 0 -1px 0 oklch(1 0 0 / 0.85)",
      edgeSurface: "inset 0 1px 0 oklch(1 0 0 / 0.9), inset 0 0 0 1px oklch(1 0 0 / 0.35)",
      edgeAccent:
        "inset 0 1px 0 oklch(1 0 0 / 0.3), inset 0 -1px 0 oklch(0 0 0 / 0.203), inset 0 0 0 1px oklch(1 0 0 / 0.07), 0 1px 2px oklch(0.25 0.03 265 / 0.06), 0 8px 18px -9px oklch(0.3 0.06 265 / 0.28)",
    },
    dark: {
      sm: "0 1px 2px oklch(0 0 0 / 0.1)",
      md: "0 1px 2px oklch(0 0 0 / 0.1), 0 12px 32px -14px oklch(0 0 0 / 0.6)",
      lg: "inset 0 1px 0 oklch(1 0 0 / 0.16), 0 24px 60px -18px oklch(0 0 0 / 0.6), 0 6px 16px -6px oklch(0 0 0 / 0.22)",
      xl: "inset 0 1px 0 oklch(1 0 0 / 0.16), 0 24px 60px -18px oklch(0 0 0 / 0.6), 0 6px 16px -6px oklch(0 0 0 / 0.22)",
      inset: "inset 0 1px 1.5px oklch(0 0 0 / 0.38), inset 0 -1px 0 oklch(1 0 0 / 0.09)",
      edgeSurface: "inset 0 1px 0 oklch(1 0 0 / 0.11), inset 0 0 0 1px oklch(1 0 0 / 0.04)",
      edgeAccent:
        "inset 0 1px 0 oklch(1 0 0), inset 0 -1px 0 oklch(0 0 0 / 0.099), inset 0 0 0 1px oklch(0 0 0 / 0.07), 0 1px 2px oklch(0 0 0 / 0.1), 0 8px 18px -9px oklch(0 0 0 / 0.6)",
    },
  },
  surfaces: {
    chrome: {
      border: "line",
      material: { blur: "regular" },
      light: { background: "oklch(0.9 0.008 265)" },
      dark: { background: "oklch(0.12 0 0)" },
    },
    inset: {
      light: { background: "oklch(0.96648 0.00454 258.325)" },
      dark: { background: "oklch(0.27274 0 0)" },
    },
    overlay: {
      light: {
        background: { color: "popover", alpha: 0.8 },
        border: "oklch(0.38 0.03 265 / 0.22)",
        material: { blur: "regular" },
        sheen: SOLID_GLASS_SHEEN_LIGHT,
      },
      dark: {
        background: { color: "popover", alpha: 0.82 },
        border: "oklch(1 0 0 / 0.13)",
        material: { blur: "regular" },
        sheen: SOLID_GLASS_SHEEN_DARK,
      },
    },
    modal: {
      light: {
        background: { color: "card", alpha: 0.86 },
        material: { blur: "regular" },
        sheen: SOLID_GLASS_SHEEN_LIGHT,
      },
      dark: {
        background: { color: "card", alpha: 0.88 },
        material: { blur: "regular" },
        sheen: SOLID_GLASS_SHEEN_DARK,
      },
    },
    hint: {
      light: {
        background: { color: "popover", alpha: 0.82 },
        border: "oklch(0.38 0.03 265 / 0.22)",
        material: { blur: "regular" },
        sheen: SOLID_GLASS_SHEEN_LIGHT,
      },
      dark: {
        background: { color: "popover", alpha: 0.84 },
        border: "oklch(1 0 0 / 0.13)",
        material: { blur: "regular" },
        sheen: SOLID_GLASS_SHEEN_DARK,
      },
    },
    glass: {
      background: "secondary",
      border: "line",
      material: { glass: "clear", blur: "regular" },
      light: { background: "secondary", sheen: SOLID_GLASS_SHEEN_LIGHT },
      dark: { background: { color: "card", alpha: 0.72 }, sheen: SOLID_GLASS_SHEEN_DARK },
    },
  },
  feedback: {
    hover: {
      fill: { light: "oklch(0.3 0.02 265 / 0.1)", dark: "oklch(1 0 0 / 0.08)" },
      surface: {
        light: { background: "oklch(0.3 0.02 265 / 0.1)", border: "line" },
        dark: { background: "oklch(1 0 0 / 0.08)", border: "line" },
      },
    },
    press: {
      scale: 1.03,
      compactScale: 1.015,
      stretch: 0.1,
      follow: 4,
      surface: {
        border: "line",
        light: { background: { color: "muted", alpha: 0.26 }, border: "line" },
        dark: { background: { color: "muted", alpha: 0.11 }, border: "line" },
      },
    },
  },
  motion: {
    spring: { stiffness: 280, damping: 26 },
    springs: {
      snappy: { stiffness: 420, damping: 32 },
      smooth: { stiffness: 280, damping: 30 },
      bouncy: { stiffness: 300, damping: 24 },
    },
    presets: {
      popoverEnter: { spring: "smooth", fromBlur: 6 },
      dialogEnter: { spring: "bouncy", fromBlur: 8 },
      indicatorGlide: { spring: "snappy" },
      reveal: { spring: "smooth" },
      themeSwitch: { kind: "dissolve", duration: 260 },
    },
  },
  controls: {
    tabs: {
      indicator: {
        border: "line",
        light: { background: "oklch(1 0 0 / 0.6)", border: "line" },
        dark: { background: "oklch(1 0 0 / 0.06)", border: "line" },
      },
    },
    button: {
      secondary: { face: "secondary", edge: "line" },
      destructive: { edge: "none" },
    },
    field: {
      face: { light: "oklch(1 0 0 / 0.6)", dark: "oklch(1 0 0 / 0.06)" },
    },
    switch: {
      thumb: {
        face: { dark: "oklch(0.97 0 0)" },
        gradient: null,
        edge: "transparent",
        checked: { face: "primary-foreground", edge: "transparent" },
      },
    },
    track: {
      face: { light: "oklch(0.3 0.02 265 / 0.15)", dark: "oklch(1 0 0 / 0.13)" },
    },
    slider: {
      thumb: {
        face: { surface: "glass" },
        gradient: null,
        edge: "line",
      },
    },
  },
});

function basePresetTheme(preset: ThemePresetId): AppTheme {
  switch (preset) {
    case "apple":
      return apple;
    case "material":
      return material;
    case "winui":
      return winui;
    case "solid-glass":
      return solidGlass;
    case "shadcn":
      return shadcn;
    case "nsh-gallery":
      return nshGallery;
    case "native":
      return nativeTheme();
  }
}

function uncast(text: string): string {
  return text.replace(OKLCH, (match: string, lightness: string, chroma: string, _hue: string, alpha: string | undefined) => {
    const amount = Number(chroma);
    if (amount === 0 || amount >= CAST_CHROMA) return match;
    if (alpha === undefined) return `oklch(${lightness} 0 0)`;
    return `oklch(${lightness} 0 0 / ${alpha})`;
  });
}

function layerInk(text: string, ink: string | undefined): string {
  const opaque = OPAQUE_OKLCH.exec(text.trim());
  if (ink === undefined || opaque === null) return uncast(text);
  const chroma = Number(opaque[1]);
  if (chroma === 0 || chroma >= CAST_CHROMA) return text;
  return ink;
}

function layerField(at: readonly string[], start: number): string | null {
  const rest = at.slice(start);
  if (rest.length === 1) return rest[0] ?? null;
  if (rest.length === 2 && LAYER_MODES.has(rest[0] ?? "")) return rest[1] ?? null;
  return null;
}

function inkFor(ink: LayerInk | undefined, field: string | null): string | undefined {
  if (ink === undefined) return undefined;
  if (field === "background" || field === "foreground" || field === "border") return ink[field];
  return undefined;
}

function surfaceRetint(text: string, at: readonly string[]): string {
  return layerInk(text, inkFor(SURFACE_INK.get(at[0] ?? ""), layerField(at, 1)));
}

function feedbackRetint(text: string, at: readonly string[]): string {
  if (at[1] !== "surface") return uncast(text);
  return layerInk(text, inkFor(FEEDBACK_INK, layerField(at, 2)));
}

function retintTree(value: unknown, at: readonly string[], retint: Retint): unknown {
  if (typeof value === "string") return retint(value, at);
  if (Array.isArray(value)) return value.map((entry: unknown, index) => retintTree(entry, [...at, String(index)], retint));
  const source = record(value);
  if (source === null) return value;
  const out: Record<string, unknown> = {};
  for (const [key, entry] of Object.entries(source)) out[key] = retintTree(entry, [...at, key], retint);
  return out;
}

function castFree<T>(value: T, retint: Retint): T {
  return retintTree(value, [], retint) as T;
}

function edged(modal: RoleSurfaceSpec<"modal">): RoleSurfaceSpec<"modal"> {
  return { ...modal, light: { ...modal.light, border: "border" }, dark: { ...modal.dark, border: "border" } };
}

function groundChrome(chrome: RoleSurfaceSpec<"chrome">): RoleSurfaceSpec<"chrome"> {
  if (!glassGround) return chrome;
  return { ...chrome, material: GLASS_GROUND, border: "line" };
}

function groundSurfaces(spec: ThemeSpec): ThemeSpec["surfaces"] {
  const neutral = castFree(spec.surfaces, surfaceRetint);
  return { ...neutral, modal: edged(neutral.modal), chrome: groundChrome(neutral.chrome) };
}

function paletteSource(id: PaletteId): Exclude<PaletteId, "default"> {
  if (id === "default") return "sacred";
  return id;
}

function buildTheme(preset: ThemePresetId, id: PaletteId): AppTheme {
  const base = basePresetTheme(preset).spec;
  const source = paletteSource(id);
  const light = easyQuranVars(source, "light");
  const dark = easyQuranVars(source, "dark");
  const app = defineTheme({
    id: `easyquran-${preset}-${id}`,
    label: `EasyQuran ${PALETTE_LABELS[id]}`,
    extends: base,
    tokens: { light: corePalette(light), dark: corePalette(dark) },
    surfaces: groundSurfaces(base),
    feedback: castFree(base.feedback, feedbackRetint),
    controls: castFree(base.controls, uncast),
  });
  return withEasyQuranVars(app, light, dark);
}

const built = new Map<string, AppTheme>();

export function paletteTheme(id: PaletteId, preset: ThemePresetId = presetState()): AppTheme {
  const key = `${preset}:${id}`;
  const cached = built.get(key);
  if (cached) return cached;
  const theme = buildTheme(preset, id);
  built.set(key, theme);
  return theme;
}

export function paletteIds(): PaletteId[] {
  const shipped = new Set(EqMeta.paletteIds());
  return PALETTE_IDS.filter((id) => id === "default" || shipped.has(id));
}

export function palettes(): PaletteInfo[] {
  return paletteIds().map((id) => {
    const swatch = vars(record(eqPalettes()[paletteSource(id)])?.swatch);
    return {
      id,
      label: PALETTE_LABELS[id],
      swatch: { light: pick(swatch, "light", "#000000"), dark: pick(swatch, "dark", "#ffffff") },
    };
  });
}

const presetState = signal<ThemePresetId>(DEFAULT_THEME_PRESET);
const paletteState = signal<PaletteId>(DEFAULT_PALETTE);
const modeState = signal<ModePreference>(DEFAULT_MODE);

export const activeThemePreset = (): ThemePresetId => presetState();
export const activePalette = (): PaletteId => paletteState();
export const activeMode = (): ModePreference => modeState();

export function applyThemePreset(preset: ThemePresetId): void {
  presetState.set(preset);
  selectTheme(paletteTheme(paletteState(), preset));
}

export function applyPalette(id: PaletteId): void {
  paletteState.set(id);
  selectTheme(paletteTheme(id, presetState()));
}

export function applyMode(mode: ModePreference): void {
  modeState.set(mode);
  setColorScheme(mode);
}

export function applyAppearance(choice: AppearanceChoice = {}): void {
  const nextPreset = choice.preset ?? presetState();
  const nextPalette = choice.palette ?? paletteState();
  presetState.set(nextPreset);
  paletteState.set(nextPalette);
  selectTheme(paletteTheme(nextPalette, nextPreset));
  applyMode(choice.mode ?? modeState());
}

export function paletteSwatch(id: PaletteId): string {
  const info = palettes().find((p) => p.id === id);
  if (!info) return "#000000";
  return isDark() ? info.swatch.dark : info.swatch.light;
}

export { colorScheme, isDark };
