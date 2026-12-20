import { clamp } from "es-toolkit";

export interface Rgb {
  r: number;
  g: number;
  b: number;
}

export interface CustomSeeds {
  bg?: string;
  accent?: string;
  pop?: string;
}

export function parseHex(hex: string): Rgb | null {
  const m = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(hex.trim());
  const raw = m?.[1];
  if (!raw) return null;
  const h = raw.length === 3 ? [...raw].map((ch) => ch + ch).join("") : raw;
  return {
    r: Number.parseInt(h.slice(0, 2), 16),
    g: Number.parseInt(h.slice(2, 4), 16),
    b: Number.parseInt(h.slice(4, 6), 16),
  };
}

const toChannel = (n: number): number => clamp(Math.round(n), 0, 255);

export function toHex({ r, g, b }: Rgb): string {
  const p = (n: number) => toChannel(n).toString(16).padStart(2, "0");
  return `#${p(r)}${p(g)}${p(b)}`;
}

export function luminance({ r, g, b }: Rgb): number {
  const ch = (v: number) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * ch(r) + 0.7152 * ch(g) + 0.0722 * ch(b);
}

export const isLight = (c: Rgb): boolean => luminance(c) > 0.45;

export interface Oklch {
  l: number;
  c: number;
  h: number;
}

function hueUnitFactor(unit: string): number {
  if (unit === "rad") return 180 / Math.PI;
  if (unit === "grad") return 0.9;
  if (unit === "turn") return 360;
  return 1;
}

const NUMBER = "(none|[0-9]+(?:\\.[0-9]+)?(?:e-?[0-9]+)?%?)";
const OKLCH_RE = new RegExp(
  `^oklch\\(\\s*${NUMBER}\\s+${NUMBER}\\s+(none|[0-9]+(?:\\.[0-9]+)?(?:deg|rad|grad|turn)?)\\s*\\)$`,
  "i",
);

function parseComponent(raw: string, scalePercent: number): number {
  if (raw === "none") return 0;
  if (raw.endsWith("%")) return (Number.parseFloat(raw) / 100) * scalePercent;
  return Number.parseFloat(raw);
}

function parseHue(hRaw: string): number | null {
  if (hRaw === "none") return 0;
  const unit = /^([0-9.]+)(deg|rad|grad|turn)?$/i.exec(hRaw);
  const magnitude = unit?.[1];
  if (!magnitude) return null;
  return Number.parseFloat(magnitude) * hueUnitFactor((unit[2] ?? "deg").toLowerCase());
}

export function parseOklch(value: string): Oklch | null {
  const m = OKLCH_RE.exec(value.trim());
  const lRaw = m?.[1];
  const cRaw = m?.[2];
  const hRaw = m?.[3];
  if (!lRaw || !cRaw || !hRaw) return null;
  const l = parseComponent(lRaw, 1);
  const c = parseComponent(cRaw, 0.4);
  const h = parseHue(hRaw);
  if (h === null || !Number.isFinite(l) || !Number.isFinite(c) || !Number.isFinite(h)) return null;
  return { l, c, h };
}

const rgbFromOklab = (l: number, a: number, b: number): Rgb => {
  const l_ = l + 0.3963377774 * a + 0.2158037573 * b;
  const m_ = l - 0.1055613458 * a - 0.0638541728 * b;
  const s_ = l - 0.0894841775 * a - 1.291485548 * b;
  const lr = l_ * l_ * l_;
  const lg = m_ * m_ * m_;
  const lb = s_ * s_ * s_;
  return {
    r: 4.0767416621 * lr - 3.3077115913 * lg + 0.2309699292 * lb,
    g: -1.2684380046 * lr + 2.6097574011 * lg - 0.3413193965 * lb,
    b: -0.0041960863 * lr - 0.7034186147 * lg + 1.707614701 * lb,
  };
};

const encodeChannel = (linear: number): number => {
  const v = linear <= 0.0031308 ? linear * 12.92 : 1.055 * linear ** (1 / 2.4) - 0.055;
  return clamp(Math.round(v * 255), 0, 255);
};

export function oklchToRgb({ l, c, h }: Oklch): Rgb {
  const rad = (h * Math.PI) / 180;
  const lab = rgbFromOklab(l, c * Math.cos(rad), c * Math.sin(rad));
  return { r: encodeChannel(lab.r), g: encodeChannel(lab.g), b: encodeChannel(lab.b) };
}

export function parseColor(value: string): Rgb | null {
  const hex = parseHex(value);
  if (hex) return hex;
  const ok = parseOklch(value);
  if (ok) return oklchToRgb(ok);
  return null;
}

export function contrastRatio(a: Rgb, b: Rgb): number {
  const la = luminance(a);
  const lb = luminance(b);
  const hi = Math.max(la, lb);
  const lo = Math.min(la, lb);
  return (hi + 0.05) / (lo + 0.05);
}

function mix(a: Rgb, b: Rgb, t: number): Rgb {
  return {
    r: a.r + (b.r - a.r) * t,
    g: a.g + (b.g - a.g) * t,
    b: a.b + (b.b - a.b) * t,
  };
}

const WHITE: Rgb = { r: 255, g: 255, b: 255 };
const BLACK: Rgb = { r: 0, g: 0, b: 0 };

const shift = (c: Rgb, t: number): Rgb => (t >= 0 ? mix(c, WHITE, t) : mix(c, BLACK, -t));

const rgba = ({ r, g, b }: Rgb, a: number): string => `rgba(${toChannel(r)}, ${toChannel(g)}, ${toChannel(b)}, ${a})`;

const linearToChannel = (y: number): number => (y <= 0.0031308 ? y * 12.92 : 1.055 * y ** (1 / 2.4) - 0.055);

function toNeutral(seed: Rgb): Rgb {
  const c = toChannel(linearToChannel(luminance(seed)) * 255);
  return { r: c, g: c, b: c };
}

const LIGHT_RAMP = {
  dir: -1,
  ink: BLACK,
  surface: 0.05,
  raised: 0.1,
  hover: 0.055,
  fg: 0.92,
  fg2: 0.76,
  fg3: 0.6,
  fg4: 0.45,
  line: 0.12,
  line2: 0.18,
  line3: 0.28,
  bg1: 0,
  bg2: 0.035,
  bg3: 0.075,
  elev: 0.4,
} as const;

const DARK_RAMP = {
  dir: 1,
  ink: WHITE,
  surface: 0.055,
  raised: 0.09,
  hover: 0.1,
  fg: 0.97,
  fg2: 0.8,
  fg3: 0.64,
  fg4: 0.48,
  line: 0.09,
  line2: 0.14,
  line3: 0.22,
  bg1: 0.055,
  bg2: 0.1,
  bg3: 0.14,
  elev: -0.28,
} as const;

function backgroundTokens(raw: Rgb) {
  const seed = toNeutral(raw);
  const light = isLight(seed);
  const ramp = light ? LIGHT_RAMP : DARK_RAMP;
  const subtle = shift(seed, ramp.dir * 0.03);
  const surface = shift(seed, ramp.surface);
  const raised = shift(seed, ramp.raised);
  const hover = shift(seed, ramp.dir * ramp.hover);
  const readerBackground = light ? raised : shift(seed, -0.2);

  return {
    "--background": toHex(seed),
    "--background-subtle": toHex(subtle),
    "--surface": toHex(surface),
    "--surface-raised": toHex(raised),
    "--surface-hover": toHex(hover),
    "--foreground": toHex(mix(seed, ramp.ink, ramp.fg)),
    "--foreground-secondary": toHex(mix(seed, ramp.ink, ramp.fg2)),
    "--muted-foreground": toHex(mix(seed, ramp.ink, ramp.fg3)),
    "--border": rgba(ramp.ink, ramp.line),
    "--border-strong": rgba(ramp.ink, ramp.line2),
    "--reader-background": toHex(readerBackground),

    "--bg": toHex(seed),
    "--bg-1": toHex(shift(seed, ramp.dir * ramp.bg1)),
    "--bg-2": toHex(shift(seed, ramp.dir * ramp.bg2)),
    "--bg-3": toHex(shift(seed, ramp.dir * ramp.bg3)),
    "--bg-elev": toHex(shift(seed, ramp.elev)),

    "--line": rgba(ramp.ink, ramp.line),
    "--line-2": rgba(ramp.ink, ramp.line2),
    "--line-3": rgba(ramp.ink, ramp.line3),

    "--fg": toHex(mix(seed, ramp.ink, ramp.fg)),
    "--fg-2": toHex(mix(seed, ramp.ink, ramp.fg2)),
    "--fg-3": toHex(mix(seed, ramp.ink, ramp.fg3)),
    "--fg-4": toHex(mix(seed, ramp.ink, ramp.fg4)),
  };
}

function accentTokens(seed: Rgb) {
  const onLight = isLight(seed);
  const on = onLight ? toHex(mix(seed, BLACK, 0.88)) : toHex(WHITE);
  return {
    "--primary": toHex(seed),
    "--primary-hover": toHex(shift(seed, onLight ? -0.08 : 0.08)),
    "--primary-foreground": on,
    "--primary-soft": rgba(seed, onLight ? 0.12 : 0.16),
    "--focus-ring": toHex(seed),

    "--on-hue-1": on,

    "--accent": toHex(seed),
    "--accent-soft": rgba(seed, 0.13),
    "--accent-line": rgba(seed, 0.32),
    "--accent-fg": on,
    "--ring": toHex(seed),
  };
}

function popTokens(seed: Rgb) {
  return {
    "--accent": toHex(seed),
    "--accent-strong": toHex(seed),
    "--accent-soft": rgba(seed, 0.13),

    "--pop": toHex(seed),
    "--pop-soft": rgba(seed, 0.13),
  };
}

export function deriveTokens(seeds: CustomSeeds) {
  const out: Record<string, string> = {};
  const bg = seeds.bg ? parseHex(seeds.bg) : null;
  const accent = seeds.accent ? parseHex(seeds.accent) : null;
  const pop = seeds.pop ? parseHex(seeds.pop) : null;
  if (bg) Object.assign(out, backgroundTokens(bg));
  if (accent) Object.assign(out, accentTokens(accent));
  if (pop) Object.assign(out, popTokens(pop));
  return out;
}

export function tokensToCss(tokens: Record<string, string>, selector = ":root"): string {
  const body = Object.entries(tokens)
    .map(([k, v]) => `  ${k}: ${v};`)
    .join("\n");
  return `${selector} {\n${body}\n}`;
}
