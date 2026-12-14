import { browser } from "$app/env";

import {
  ACCENTS,
  DEFAULT_MODE,
  DEFAULT_PALETTE,
  PALETTES,
  PALETTE_TO_SURFACE,
  SURFACES,
  SURFACE_TO_PALETTE,
  type AccentId,
  type AppearanceMode,
  type PaletteId,
  type SurfaceId,
  type ThemeMode,
} from "#lib/config/site.js";
import {
  asLiteral,
  asObject,
  asString,
  onStorageKey,
  readJSON,
  writeJSON,
} from "#lib/storage/index.js";
import { deriveTokens, tokensToCss, type CustomSeeds } from "#lib/theme/derive.js";

const STORAGE_KEY = "easyquran.prefs";

const CUSTOM_PROPS = [
  "--background",
  "--background-subtle",
  "--surface",
  "--surface-raised",
  "--surface-hover",
  "--foreground",
  "--foreground-secondary",
  "--muted-foreground",
  "--border",
  "--border-strong",
  "--reader-background",
  "--primary",
  "--primary-hover",
  "--primary-foreground",
  "--primary-soft",
  "--focus-ring",
  "--accent",
  "--accent-strong",
  "--accent-soft",
  "--bg",
  "--bg-1",
  "--bg-2",
  "--bg-3",
  "--bg-elev",
  "--line",
  "--line-2",
  "--line-3",
  "--fg",
  "--fg-2",
  "--fg-3",
  "--fg-4",
  "--accent-line",
  "--accent-fg",
  "--ring",
  "--pop",
  "--pop-soft",
] as const;

export interface Prefs {
  theme: ThemeMode;
  surface: SurfaceId;
  accent: AccentId;
  palette?: PaletteId;
  mode?: AppearanceMode;
  custom: CustomSeeds;
  instantResume: boolean;
  audioPlayer?: AudioPlayerPlacement;
  showTweaksFloater?: boolean;
}

export const AUDIO_PLAYER_PLACEMENTS = ["reader", "everywhere"] as const;
export type AudioPlayerPlacement = (typeof AUDIO_PLAYER_PLACEMENTS)[number];
export const DEFAULT_AUDIO_PLAYER: AudioPlayerPlacement = "reader";

type PrefPatch = Partial<Prefs>;

// eslint-disable-next-line anti-slop/no-unknown-parameters -- guards asObject() dictionary values (raw localStorage JSON); the string check below is the parse
const isHex = (v: unknown): v is string => {
  const s = asString(v);
  return s !== undefined && /^#[0-9a-f]{6}$/i.test(s);
};

// eslint-disable-next-line anti-slop/no-unknown-parameters -- raw is the untyped localStorage JSON boundary (asObject value); this function is the parser (isHex validates each seed)
function cleanCustom(raw: unknown): CustomSeeds {
  const out: CustomSeeds = {};
  const c = asObject(raw);
  if (!c) return out;
  if (isHex(c.bg)) out.bg = c.bg;
  if (isHex(c.accent)) out.accent = c.accent;
  if (isHex(c.pop)) out.pop = c.pop;
  return out;
}

function systemPrefersDark(): boolean {
  if (!browser) return true;
  return window.matchMedia("(prefers-color-scheme: dark)").matches;
}

export function resolveMode(mode: AppearanceMode, fallback: ThemeMode): ThemeMode {
  if (mode === "system") return systemPrefersDark() ? "dark" : "light";
  return mode === "light" || mode === "dark" ? mode : fallback;
}

function load(): Prefs {
  const base: Prefs = {
    theme: "dark",
    surface: PALETTE_TO_SURFACE[DEFAULT_PALETTE],
    accent: "emerald",
    palette: DEFAULT_PALETTE,
    mode: DEFAULT_MODE,
    instantResume: false,
    showTweaksFloater: false,
    custom: {},
  };
  if (!browser) return base;
  const stored = asObject(readJSON(STORAGE_KEY));
  if (!stored) return base;

  const legacySurface = SURFACES.find((s) => s.id === stored.surface)?.id;
  const mode: AppearanceMode =
    asLiteral(stored.mode, ["light", "dark", "system"] as const) ??
    asLiteral(stored.theme, ["light", "dark"] as const) ??
    DEFAULT_MODE;
  const palette: PaletteId =
    PALETTES.find((p) => p.id === stored.palette)?.id ??
    (legacySurface ? SURFACE_TO_PALETTE[legacySurface] : undefined) ??
    DEFAULT_PALETTE;
  return {
    theme: resolveMode(mode, base.theme),
    surface: PALETTE_TO_SURFACE[palette],
    accent: ACCENTS.find((a) => a.id === stored.accent)?.id ?? base.accent,
    palette,
    mode,
    custom: cleanCustom(stored.custom),
    instantResume: stored.instantResume === true,
    audioPlayer: asLiteral(stored.audioPlayer, AUDIO_PLAYER_PLACEMENTS) ?? DEFAULT_AUDIO_PLAYER,
    showTweaksFloater: stored.showTweaksFloater === true,
  };
}

function loadDefaults(): Prefs {
  return {
    theme: "dark",
    surface: PALETTE_TO_SURFACE[DEFAULT_PALETTE],
    accent: "emerald",
    palette: DEFAULT_PALETTE,
    mode: DEFAULT_MODE,
    instantResume: false,
    showTweaksFloater: false,
    custom: {},
  };
}

class PrefsStore {
  #prefs = $state<Prefs>(loadDefaults());
  #hydrated = false;

  hydrate(): void {
    if (this.#hydrated || !browser) return;
    this.#hydrated = true;
    this.#prefs = { ...this.#prefs, ...load() };
    onStorageKey(STORAGE_KEY, () => {
      this.#prefs = load();
      this.apply();
    });
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    mq.addEventListener("change", () => {
      if (this.#prefs.mode === "system") this.apply();
    });
  }

  get current(): Readonly<Prefs> {
    return this.#prefs;
  }
  get theme(): ThemeMode {
    return resolveMode(this.mode, this.#prefs.theme);
  }
  get surface(): SurfaceId {
    return this.#prefs.surface;
  }
  get accent(): AccentId {
    return this.#prefs.accent;
  }
  get palette(): PaletteId {
    return this.#prefs.palette ?? DEFAULT_PALETTE;
  }
  get mode(): AppearanceMode {
    return this.#prefs.mode ?? DEFAULT_MODE;
  }
  get instantResume(): boolean {
    return this.#prefs.instantResume;
  }
  get audioPlayer(): AudioPlayerPlacement {
    return this.#prefs.audioPlayer ?? DEFAULT_AUDIO_PLAYER;
  }
  get showTweaksFloater(): boolean {
    return this.#prefs.showTweaksFloater === true;
  }
  get custom(): Readonly<CustomSeeds> {
    return this.#prefs.custom;
  }
  get hasCustom(): boolean {
    const c = this.#prefs.custom;
    return Boolean(c.bg || c.accent || c.pop);
  }

  get customTokens(): Record<string, string> {
    return deriveTokens(this.#prefs.custom);
  }

  css(): string {
    const selector = `[data-palette="${this.palette}"][data-mode="${this.theme}"]`;
    return tokensToCss(this.customTokens, selector);
  }

  apply(): void {
    if (!browser) return;
    const el = document.documentElement;
    el.dataset.palette = this.palette;
    el.dataset.mode = this.theme;
    el.classList.toggle("dark", this.theme === "dark");
    el.classList.toggle("light", this.theme !== "dark");
    delete el.dataset.theme;
    delete el.dataset.surface;
    delete el.dataset.accent;

    const tokens = this.customTokens;
    for (const prop of CUSTOM_PROPS) {
      const value = tokens[prop];
      if (value) el.style.setProperty(prop, value);
      else el.style.removeProperty(prop);
    }
  }

  set(patch: PrefPatch): void {
    const next: Prefs = { ...this.#prefs, ...patch };
    if (next.palette) next.surface = PALETTE_TO_SURFACE[next.palette];
    if (patch.mode) next.theme = resolveMode(patch.mode, next.theme);
    this.#prefs = next;
    if (browser) {
      writeJSON(STORAGE_KEY, this.#prefs);
      this.apply();
      window.dispatchEvent(new CustomEvent("easyquran:pref", { detail: patch }));
    }
  }

  /** @deprecated use setMode */
  setTheme(theme: ThemeMode): void {
    this.setMode(theme);
  }
  setMode(mode: AppearanceMode): void {
    this.set({ mode, theme: resolveMode(mode, this.theme) });
  }
  /** @deprecated use setPalette */
  setSurface(surface: SurfaceId): void {
    this.setPalette(SURFACE_TO_PALETTE[surface]);
  }
  setPalette(palette: PaletteId): void {
    this.set({ palette });
  }
  setAccent(accent: AccentId): void {
    const { accent: _dropped, ...rest } = this.#prefs.custom;
    this.set({ accent, custom: rest });
  }
  setInstantResume(value: boolean): void {
    this.set({ instantResume: value });
  }
  setAudioPlayer(value: AudioPlayerPlacement): void {
    this.set({ audioPlayer: value });
  }
  setShowTweaksFloater(value: boolean): void {
    this.set({ showTweaksFloater: value });
  }
  toggleTheme(): void {
    this.setMode(this.theme === "dark" ? "light" : "dark");
  }

  setCustom(key: keyof CustomSeeds, hex: string | undefined): void {
    const next = { ...this.#prefs.custom };
    if (hex && isHex(hex)) next[key] = hex;
    else delete next[key];
    this.set({ custom: next });
  }

  clearCustom(): void {
    this.set({ custom: {} });
  }

  reset(): void {
    this.set(loadDefaults());
  }
}

export const prefs = new PrefsStore();
