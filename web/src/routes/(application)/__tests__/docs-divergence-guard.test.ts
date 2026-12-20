import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";

import { describe, expect, it } from "vitest";

function findRepoRoot(): string {
  let dir = process.cwd();
  for (let i = 0; i < 12; i += 1) {
    if (existsSync(resolve(dir, "docs/contracts/quran-system.md")) && existsSync(resolve(dir, "AGENTS.md"))) {
      return dir;
    }
    dir = resolve(dir, "..");
  }
  throw new Error("docs-divergence-guard: could not locate repo root from " + process.cwd());
}

const ROOT = findRepoRoot();
const QURAN_SYSTEM = readFileSync(resolve(ROOT, "docs/contracts/quran-system.md"), "utf8");
const AGENTS = readFileSync(resolve(ROOT, "AGENTS.md"), "utf8");

const TRANSLATED_MARKER = /translated|\/app\/t\/|\/\[surah\]\/t\/|\/t\/\[lang\]/i;
const SSG_MARKER = /\bSSG\b|prerender/i;
const NEGATION = /\b(?:never|not|no|without|cannot|may\s+not|isn't|aren't|doesn't|don't|won't)\b/i;
const ARABIC_SCOPE = /\bArabic\b/i;

function sentences(text: string): string[] {
  return text.split(/(?<=[.!?])\s+|\n+/);
}

function translatedSsgClaims(text: string): string[] {
  return sentences(text).filter(
    (s) => TRANSLATED_MARKER.test(s) && SSG_MARKER.test(s) && !NEGATION.test(s) && !ARABIC_SCOPE.test(s),
  );
}

const BARE_APP_GLOB = /(?:\/app\/\*\*|\(application\)\/\*\*)(?!\*)/;

function bareAppPrerenderClaims(text: string): string[] {
  return sentences(text).filter((s) => BARE_APP_GLOB.test(s) && SSG_MARKER.test(s) && !NEGATION.test(s));
}

const REMOTE_META = /\b(?:remote\s+catalogue|remote\s+metadata|catalogue\s+metadata|eq-data-v1\s+metadata)\b/i;
const PARTIAL_DB =
  /\b(?:partially[\s-]written|partial\s+(?:db|database|file|download)|incomplete\s+(?:db|database|file|download|write))\b/i;
const SELECTS_BYTES =
  /\b(?:selects?|determines?|chooses?|picks?|drives?|controls?|directs?|sources?)\b[^.;]*(?:bytes?|\bsizes?\b|\bpaths?\b|r2Path|delivery(?:\s+origin)?|\borigins?\b)/i;
const ACTIVE_STATE =
  /\b(?:becomes?|can\s+become|go(?:es)?\s+(?:live|active)|activat\w+|(?:is|stays?|remains?)\s+active|made\s+active)\b/i;

function artifactSafetyClaims(text: string): string[] {
  return sentences(text).filter(
    (s) =>
      !NEGATION.test(s) &&
      ((REMOTE_META.test(s) && SELECTS_BYTES.test(s)) || (PARTIAL_DB.test(s) && ACTIVE_STATE.test(s))),
  );
}

const MD_LINK = /\[([^\]]+)\]\(([^)]+)\)/g;

function repoFileLinks(text: string, base: string): { label: string; target: string; path: string }[] {
  const out: { label: string; target: string; path: string }[] = [];
  for (const m of text.matchAll(MD_LINK)) {
    const target = (m[2] ?? "").trim();
    if (/^(?:https?:|mailto:|#)/.test(target)) continue;
    out.push({ label: m[1] ?? "", target, path: resolve(base, target) });
  }
  return out;
}

describe("docs divergence guard (W9)", () => {
  it("docs/contracts/quran-system.md never claims translated routes are SSG/prerendered", () => {
    expect(translatedSsgClaims(QURAN_SYSTEM), "translated-as-SSG claim leaked into quran-system.md").toEqual([]);
  });

  it("docs/contracts/quran-system.md never claims bare /app/** is prerendered (unscoped)", () => {
    expect(
      bareAppPrerenderClaims(QURAN_SYSTEM),
      "unscoped /app/** prerender claim leaked into quran-system.md",
    ).toEqual([]);
  });

  it("docs/contracts/quran-system.md never asserts an unsupported artifact-safety claim (W9 #7)", () => {
    expect(
      artifactSafetyClaims(QURAN_SYSTEM),
      "unsupported artifact-safety claim (remote metadata selecting bytes / partial DB becoming active) leaked into quran-system.md",
    ).toEqual([]);
  });

  it("AGENTS.md markdown links to repo files resolve", () => {
    const links = repoFileLinks(AGENTS, ROOT);
    for (const l of links) {
      expect(existsSync(l.path), `broken AGENTS.md link [${l.label}](${l.target}) -> ${l.path}`).toBe(true);
    }
  });

  it("docs/contracts/quran-system.md markdown links to repo files resolve", () => {
    const links = repoFileLinks(QURAN_SYSTEM, resolve(ROOT, "docs/contracts"));
    for (const l of links) {
      expect(existsSync(l.path), `broken quran-system.md link [${l.label}](${l.target}) -> ${l.path}`).toBe(true);
    }
  });

  it("detectors flag the banned claims (the guard is not toothless)", () => {
    expect(translatedSsgClaims("Translated reader routes are SSG.")).toHaveLength(1);
    expect(translatedSsgClaims("The /app/t/** family is prerendered.")).toHaveLength(1);
    expect(translatedSsgClaims("Translated pages are prerendered.")).toHaveLength(1);

    expect(translatedSsgClaims("Translated pages render SSR + disk-TTL. Never SSG.")).toHaveLength(0);
    expect(translatedSsgClaims("Arabic = SSG. Translated pages = SSR on Bun.")).toHaveLength(0);
    expect(translatedSsgClaims("no /app/t/** path may be described as SSG.")).toHaveLength(0);

    expect(bareAppPrerenderClaims("All of /app/** is prerendered.")).toHaveLength(1);
    expect(bareAppPrerenderClaims("All of (application)/** is prerendered.")).toHaveLength(1);
    expect(bareAppPrerenderClaims("/app/<surah> is prerendered.")).toHaveLength(0);
    expect(bareAppPrerenderClaims("/<surah> is prerendered.")).toHaveLength(0);

    expect(artifactSafetyClaims("Remote catalogue metadata selects Quran bytes for each download.")).toHaveLength(1);
    expect(artifactSafetyClaims("The remote catalogue determines the delivery path.")).toHaveLength(1);
    expect(artifactSafetyClaims("Remote metadata controls delivery.")).toHaveLength(1);
    expect(artifactSafetyClaims("A partially written DB becomes active.")).toHaveLength(1);
    expect(artifactSafetyClaims("Partially-written databases can become active before validation.")).toHaveLength(1);

    expect(
      artifactSafetyClaims(
        "remote catalogue metadata may describe availability but never selects Quran bytes, size, or a delivery origin, and eq-data-v1 metadata is bounded the same way.",
      ),
    ).toHaveLength(0);
    expect(artifactSafetyClaims("A partially written DB can never become active.")).toHaveLength(0);
    expect(
      artifactSafetyClaims(
        "Production download specs are reconstructed from baked {id, sizeBytes, r2Path, sameOriginDeliveryPath} maps.",
      ),
    ).toHaveLength(0);
    expect(
      artifactSafetyClaims(
        "Downloads stage into an id-scoped temp file before the {sourceId, activeFile} pointer switches atomically.",
      ),
    ).toHaveLength(0);
    expect(artifactSafetyClaims("The web's baked catalogue is a flat positional array.")).toHaveLength(0);
  });
});
