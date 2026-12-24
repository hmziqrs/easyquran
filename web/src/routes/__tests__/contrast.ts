import { contrastRatio, parseColor } from "../../lib/theme/derive.ts";

export const PALETTE_IDS = ["sacred", "ink", "sepia", "sapphire"] as const;
export const BLOCK_MODES = ["light", "dark"] as const;

export interface PairSpec {
  fg: string;
  bg: string;
  min: number;
  additive?: boolean;
}

const BORDER_FLOOR = 1.1;

const huePairs: PairSpec[] = [1, 2, 3, 4, 5, 6, 7, 8].map((n) => ({
  fg: `--on-hue-${n}`,
  bg: `--hue-${n}`,
  min: 4.5,
  additive: true,
}));

export const CONTRAST_PAIRS: PairSpec[] = [
  { fg: "--foreground", bg: "--background", min: 7 },
  { fg: "--foreground-secondary", bg: "--background", min: 4.5 },
  { fg: "--muted-foreground", bg: "--background", min: 4.5 },
  { fg: "--muted-foreground", bg: "--surface", min: 4.5 },
  { fg: "--primary-foreground", bg: "--primary", min: 4.5 },
  ...huePairs,
  { fg: "--quran-foreground", bg: "--reader-background", min: 7 },
  { fg: "--translation-foreground", bg: "--reader-background", min: 4.5 },
  { fg: "--border", bg: "--background", min: BORDER_FLOOR },
];

export interface BlockTokenMap {
  palette: string;
  mode: string;
  tokens: Map<string, string>;
}

function extractBlockTokens(css: string, palette: string, mode: string): BlockTokenMap | null {
  const marker = `[data-palette="${palette}"][data-mode="${mode}"]`;
  const start = css.indexOf(marker);
  if (start < 0) return null;
  const open = css.indexOf("{", start);
  const close = css.indexOf("\n}", open);
  if (open < 0 || close < 0) return null;
  const tokens = new Map<string, string>();
  for (const m of css.slice(open + 1, close).matchAll(/(--[a-z0-9-]+)\s*:\s*([^;]+);/g)) {
    const key = m[1];
    const value = m[2];
    if (key !== undefined && value !== undefined) tokens.set(key, value.trim());
  }
  return { palette, mode, tokens };
}

export function paletteBlocks(css: string): BlockTokenMap[] {
  const out: BlockTokenMap[] = [];
  for (const palette of PALETTE_IDS) {
    for (const mode of BLOCK_MODES) {
      const block = extractBlockTokens(css, palette, mode);
      if (block) out.push(block);
    }
  }
  return out;
}

export type RowStatus = "pass" | "fail" | "skipped";

export interface ContrastRow {
  palette: string;
  mode: string;
  fg: string;
  bg: string;
  fgRaw: string | undefined;
  bgRaw: string | undefined;
  ratio: number | null;
  min: number;
  status: RowStatus;
  message: string;
}

export interface ContrastReport {
  rows: ContrastRow[];
  failures: ContrastRow[];
  blockCount: number;
}

function evaluatePair(block: BlockTokenMap, pair: PairSpec, activated: ReadonlySet<string>): ContrastRow {
  const fgRaw = block.tokens.get(pair.fg);
  const bgRaw = block.tokens.get(pair.bg);
  const where = `${block.palette} ${block.mode}`;
  if (fgRaw === undefined || bgRaw === undefined) {
    const skip = pair.additive && !activated.has(`${pair.fg}|${pair.bg}`);
    let message = `${where}: missing token ${fgRaw === undefined ? pair.fg : pair.bg}`;
    if (skip) message = `${where}: ${pair.fg}/${pair.bg} not defined yet (additive token)`;
    else if (pair.additive) message += " (additive pair is defined in other blocks)";
    return {
      palette: block.palette,
      mode: block.mode,
      fg: pair.fg,
      bg: pair.bg,
      fgRaw,
      bgRaw,
      ratio: null,
      min: pair.min,
      status: skip ? "skipped" : "fail",
      message,
    };
  }
  const fg = parseColor(fgRaw);
  const bg = parseColor(bgRaw);
  if (!fg || !bg) {
    return {
      palette: block.palette,
      mode: block.mode,
      fg: pair.fg,
      bg: pair.bg,
      fgRaw,
      bgRaw,
      ratio: null,
      min: pair.min,
      status: "fail",
      message: `${where}: unparseable value ${!fg ? fgRaw : bgRaw}`,
    };
  }
  const ratio = contrastRatio(fg, bg);
  return {
    palette: block.palette,
    mode: block.mode,
    fg: pair.fg,
    bg: pair.bg,
    fgRaw,
    bgRaw,
    ratio,
    min: pair.min,
    status: ratio >= pair.min ? "pass" : "fail",
    message: `${where}: ${pair.fg} (${fgRaw}) on ${pair.bg} (${bgRaw}) = ${ratio.toFixed(2)}:1, needs ${pair.min}:1`,
  };
}

export function evaluateContrast(css: string): ContrastReport {
  const rows: ContrastRow[] = [];
  const blocks = paletteBlocks(css);
  const activated = new Set<string>();
  for (const pair of CONTRAST_PAIRS) {
    if (!pair.additive) continue;
    if (blocks.some((b) => b.tokens.has(pair.fg) && b.tokens.has(pair.bg))) {
      activated.add(`${pair.fg}|${pair.bg}`);
    }
  }
  for (const block of blocks) {
    for (const pair of CONTRAST_PAIRS) {
      rows.push(evaluatePair(block, pair, activated));
    }
  }
  return { rows, failures: rows.filter((r) => r.status === "fail"), blockCount: blocks.length };
}
