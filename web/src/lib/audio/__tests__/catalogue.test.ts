import { readFileSync } from "node:fs";

import { describe, expect, it } from "vite-plus/test";

import { AUDIO_CATALOGUE, AUDIO_ENABLED, defaultRecordingId, recordingById } from "../catalogue";
import { cacheAudioFile, cachedAudioObjectUrl, offlineAllowed } from "../offline";
import { isAllowedAudioUrl, resolveAyahAudio } from "../url";

const EXPECTED_FIRST_AYAH_URLS = new Map([
  ["qf-alafasy", "https://verses.quran.foundation/Alafasy/mp3/001001.mp3"],
  ["qf-husary", "https://mirrors.quranicaudio.com/everyayah/Husary_64kbps/001001.mp3"],
]);

function recordingOrigins(): string[] {
  return [...new Set(AUDIO_CATALOGUE.recordings.map((r) => new URL(r.urlTemplate).origin))];
}

function source(path: string): string {
  return readFileSync(new URL(path, import.meta.url), "utf8");
}

describe("shipped audio catalogue", () => {
  it("lists the two Quran Foundation recordings, streaming-only", () => {
    expect(AUDIO_ENABLED).toBe(true);
    expect(defaultRecordingId()).toBe("qf-alafasy");
    expect(AUDIO_CATALOGUE.recordings.map((r) => r.id)).toEqual(["qf-alafasy", "qf-husary"]);
    for (const recording of AUDIO_CATALOGUE.recordings) {
      expect(recording.offlineAllowed).toBe(false);
      expect(offlineAllowed(recording)).toBe(false);
      expect(recording.timing.kind).toBe("file-per-ayah");
      expect(AUDIO_CATALOGUE.reciters.some((r) => r.id === recording.reciterId)).toBe(true);
      const resolved = resolveAyahAudio(recording, { surah: 1, ayah: 1 }, 7);
      expect(resolved?.url).toBe(EXPECTED_FIRST_AYAH_URLS.get(recording.id));
      expect(isAllowedAudioUrl(resolved?.url ?? "")).toBe(true);
    }
  });

  it("refuses to cache or serve a streaming-only recording offline", async () => {
    const recording = recordingById("qf-alafasy");
    if (!recording) throw new Error("qf-alafasy missing");
    const url = EXPECTED_FIRST_AYAH_URLS.get("qf-alafasy") ?? "";
    expect(await cacheAudioFile(recording, url)).toBe("failed");
    expect(await cachedAudioObjectUrl(recording, url)).toBeNull();
  });

  it("allows every recording origin in each CSP media-src, with no wildcard", () => {
    const media = `media-src 'self' blob: ${recordingOrigins().join(" ")}`;
    for (const path of [
      "../../../../static/_headers",
      "../../../hooks.server.ts",
      "../../../../server.ts",
    ]) {
      const text = source(path);
      expect(text).toContain(media);
      expect(/media-src[^;"]*\*/u.test(text)).toBe(false);
    }
  });
});
