import { existsSync, readFileSync, readdirSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const SELF = fileURLToPath(import.meta.url);
const WEB = path.resolve(path.dirname(SELF), "../../../..");
const BUILD = path.join(WEB, "build");
const CLIENT = path.join(BUILD, "client");
const PRERENDERED = path.join(BUILD, "prerendered");
const META = path.join(WEB, "static/quran-meta");
const SNAPSHOT_NAME = "quran-data.json";
const SNAPSHOT = path.join(META, SNAPSHOT_NAME);
const IGNORED_SOURCE_DIRECTORIES = new Set([".svelte-kit", ".vite", "baselines", "build", "node_modules", "static"]);
const SOURCE_EXTENSION_PATTERN = /[.](?:cjs|js|mjs|svelte|ts)$/;
const STATIC_IMPORT_PATTERN =
  /(?:\b(?:import|export)\s+(?:[^"'\n]+\s+from\s+)?["'][^"']*quran-data[.]json|\bimport\s*\(\s*["'][^"']*quran-data[.]json)/;
const DIGEST_PATTERN = /^[a-f0-9]{64}$/;
const TEXT_EXTENSIONS = new Set([".html", ".json", ".js", ".css", ".xml", ".txt"]);

function filesUnder(root: string, ignoredDirectories: ReadonlySet<string> = new Set()): string[] {
  if (!existsSync(root)) return [];
  const files: string[] = [];
  const stack = [root];
  while (stack.length > 0) {
    const current = stack.pop();
    if (current === undefined) break;
    for (const entry of readdirSync(current, { withFileTypes: true })) {
      const full = path.join(current, entry.name);
      if (entry.isDirectory() && !ignoredDirectories.has(entry.name)) {
        stack.push(full);
      } else if (!entry.isDirectory()) {
        files.push(full);
      }
    }
  }
  return files;
}

function readSnapshotDigest(): string {
  const snapshot = JSON.parse(readFileSync(SNAPSHOT, "utf8")) as unknown[];
  expect(snapshot.length).toBe(8);
  const source = snapshot[0] as unknown[];
  const digest = source?.[0];
  expect(typeof digest).toBe("string");
  expect(digest).toMatch(DIGEST_PATTERN);
  return digest as string;
}

describe("quran data boundary", () => {
  it("keeps exactly one immutable snapshot named quran-data.json", () => {
    expect(existsSync(SNAPSHOT), `${SNAPSHOT_NAME} is required`).toBe(true);
    const trackedSnapshots = filesUnder(META).filter((file) => file.endsWith(".json"));
    expect(trackedSnapshots).toEqual([SNAPSHOT]);
    expect(existsSync(path.join(META, "v1")), "versioned data directories are forbidden").toBe(false);
  });

  it("forbids static source imports of quran-data.json", () => {
    const staticImports = filesUnder(WEB, IGNORED_SOURCE_DIRECTORIES).filter((file) => {
      if (file === SELF) return false;
      if (!SOURCE_EXTENSION_PATTERN.test(file)) return false;
      return STATIC_IMPORT_PATTERN.test(readFileSync(file, "utf8"));
    });
    expect(
      staticImports.map((file) => path.relative(WEB, file)),
      "snapshot has a static source import",
    ).toEqual([]);
  });

  it("keeps snapshot root schema and provenance digest valid", () => {
    readSnapshotDigest();
  });

  it.skipIf(!existsSync(BUILD))("copies snapshot verbatim into build output without leaking into bundles", () => {
    const digest = readSnapshotDigest();
    const builtSnapshot = path.join(CLIENT, `quran-meta/${SNAPSHOT_NAME}`);
    expect(existsSync(builtSnapshot), `build/client/quran-meta/${SNAPSHOT_NAME} is missing`).toBe(true);
    const prerenderedSnapshot = path.join(PRERENDERED, `quran-meta/${SNAPSHOT_NAME}`);
    const copies = [builtSnapshot, prerenderedSnapshot].filter((file) => existsSync(file));
    for (const copy of copies) expect(readFileSync(copy).equals(readFileSync(SNAPSHOT))).toBe(true);

    const leaked = filesUnder(BUILD).filter((file) => {
      if (copies.includes(file)) return false;
      if (!TEXT_EXTENSIONS.has(path.extname(file))) return false;
      return readFileSync(file, "utf8").includes(digest);
    });
    expect(
      leaked.map((file) => path.relative(BUILD, file)),
      "source snapshot leaked into build output",
    ).toEqual([]);

    const serviceWorker = path.join(CLIENT, "service-worker.js");
    expect(existsSync(serviceWorker), "build/client/service-worker.js is missing").toBe(true);
    expect(readFileSync(serviceWorker, "utf8").includes(digest)).toBe(false);

    for (const routeFile of ["al-fatihah.html", "al-fatihah/__data.json"]) {
      const routePath = path.join(PRERENDERED, routeFile);
      expect(existsSync(routePath), `representative route output is missing: ${routeFile}`).toBe(true);
      expect(readFileSync(routePath, "utf8").includes(SNAPSHOT_NAME)).toBe(false);
    }
  });
});
