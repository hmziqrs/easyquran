import type { Highlight } from "#lib/quran/search/types.js";

export interface SectionHit {
  readonly surah: number;
  readonly ayah: number;
  readonly text: string;
  readonly highlights: readonly Highlight[];
}

export type SectionPhase = "idle" | "loading" | "more" | "done" | "error" | "gated";

export type SectionGate = "arabic" | "rtl";

export interface SectionState {
  readonly id: string;
  readonly kind: "arabic" | "translation";
  phase: SectionPhase;
  gate: SectionGate | null;
  hits: SectionHit[];
  total: number;
  offset: number;
  limit: number;
}

export interface SurahSuggestion {
  readonly num: number;
  readonly name: string;
  readonly transliteration: string;
  readonly arabic: string;
  readonly meaning: string;
  readonly score: number;
}
