export const SITE = {
  name: "EasyQuran",
  domain: "easyquran.fyi",
  url: "https://easyquran.fyi",
  github: "https://github.com/hmziqrs",
  maker: "oxlabs",
  makerUrl: "https://oxlabs.dev",
  owner: "hmziq.rs",
  ownerUrl: "https://hmziq.rs",
  contactEmail: "hello@easyquran.fyi",
  abuseEmail: "hello@easyquran.fyi",
  tanzilUrl: "https://tanzil.net",
} as const;

import { dev } from "$app/env";
import { PUBLIC_ENV, PUBLIC_QURAN_API_BASE } from "$app/env/public";

import { QuranDataEnvironment, resolveQuranArtifactBase, resolveQuranDataEnvironment } from "#lib/quran/environment.js";
import { registeredSourceProfiles } from "#lib/quran/view/source-profiles.js";

const PUBLIC_API_BASE = (PUBLIC_QURAN_API_BASE ?? "").replace(/\/+$/, "");
const QURAN_DATA_ENVIRONMENT = resolveQuranDataEnvironment(
  PUBLIC_ENV,
  dev ? QuranDataEnvironment.Local : QuranDataEnvironment.Production,
);
const QURAN_ARTIFACT_BASE = resolveQuranArtifactBase(QURAN_DATA_ENVIRONMENT);

const QURAN_ARTIFACTS = Object.freeze(
  registeredSourceProfiles().map((profile) => ({
    id: profile.sourceId,
    sizeBytes: profile.artifact.sizeBytes,
    downloadUrl: `${QURAN_ARTIFACT_BASE}/${profile.artifact.r2Path}`,
  })),
);

export const QURAN = {
  apiBase: PUBLIC_API_BASE,
  dataEnvironment: QURAN_DATA_ENVIRONMENT,
  artifactBase: QURAN_ARTIFACT_BASE,
  scripts: QURAN_ARTIFACTS,
} as const;

export type ThemeMode = "dark" | "light";
export type AccentId = "emerald" | "gold" | "azure" | "plum";
export type SurfaceId = "ink" | "paper" | "slate" | "mocha" | "contrast";

export type PaletteId = "sacred" | "ink" | "sepia" | "sapphire";

export type AppearanceMode = "light" | "dark" | "system";

export const APPEARANCE_MODES: readonly AppearanceMode[] = ["light", "dark", "system"] as const;

export interface PaletteDef {
  id: PaletteId;
  accentHex: { light: string; dark: string };
}

export const PALETTES: PaletteDef[] = [
  {
    id: "sacred",
    accentHex: {
      light: "var(--palette-swatch-sacred-light)",
      dark: "var(--palette-swatch-sacred-dark)",
    },
  },
  {
    id: "ink",
    accentHex: {
      light: "var(--palette-swatch-ink-light)",
      dark: "var(--palette-swatch-ink-dark)",
    },
  },
  {
    id: "sepia",
    accentHex: {
      light: "var(--palette-swatch-sepia-light)",
      dark: "var(--palette-swatch-sepia-dark)",
    },
  },
  {
    id: "sapphire",
    accentHex: {
      light: "var(--palette-swatch-sapphire-light)",
      dark: "var(--palette-swatch-sapphire-dark)",
    },
  },
];

export const SURFACE_TO_PALETTE = {
  ink: "ink",
  paper: "sepia",
  slate: "sapphire",
  mocha: "sacred",
  contrast: "ink",
} as const satisfies Record<SurfaceId, PaletteId>;

export const PALETTE_TO_SURFACE = {
  sacred: "mocha",
  ink: "ink",
  sepia: "paper",
  sapphire: "slate",
} as const satisfies Record<PaletteId, SurfaceId>;

export const DEFAULT_PALETTE: PaletteId = "sacred";
export const DEFAULT_MODE: AppearanceMode = "dark";

export interface AccentDef {
  id: AccentId;
}

export const ACCENTS: AccentDef[] = [{ id: "emerald" }, { id: "gold" }, { id: "azure" }, { id: "plum" }];

export interface SurfaceDef {
  id: SurfaceId;
}

export const SURFACES: SurfaceDef[] = [
  { id: "ink" },
  { id: "paper" },
  { id: "slate" },
  { id: "mocha" },
  { id: "contrast" },
];

export interface ThemeDefaults {
  theme: ThemeMode;
  accent: AccentId;
  surface: SurfaceId;
}

export const DEFAULTS: ThemeDefaults = {
  theme: "dark",
  accent: "emerald",
  surface: "ink",
};
