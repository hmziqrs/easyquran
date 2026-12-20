import { sumBy } from "es-toolkit";

import type { DownloadProgress } from "#lib/data/quran-types.js";
import { isArabicSourceId } from "#lib/data/quran-types.js";

export interface ScriptArtifact {
  readonly id: string;
  readonly sizeBytes: number;
}

export function quranRunFraction(download: DownloadProgress | null, scripts: readonly ScriptArtifact[]): number | null {
  if (!download) return null;
  if (!isArabicSourceId(download.script)) {
    return download.total > 0 ? Math.min(1, download.loaded / download.total) : null;
  }
  const totalBytes = sumBy(scripts, (s) => s.sizeBytes);
  if (totalBytes <= 0) return null;
  let done = 0;
  for (const s of scripts) {
    if (s.id === download.script) {
      return Math.min(1, (done + Math.min(download.loaded, s.sizeBytes)) / totalBytes);
    }
    done += s.sizeBytes;
  }
  return null;
}

export function toPercent(fraction: number | null): number {
  return fraction === null ? 0 : Math.round(fraction * 100);
}

export function milestonePercent(pct: number): number {
  return Math.min(100, Math.floor(pct / 25) * 25);
}
