import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

const SRC_ROOT = join(process.cwd(), "src");

function collectSources(dir: string, out = new Map<string, string>()): Map<string, string> {
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    if (name === "node_modules" || name === ".svelte-kit") continue;
    if (statSync(full).isDirectory()) {
      collectSources(full, out);
      continue;
    }
    if (!name.endsWith(".svelte") && !name.endsWith(".ts")) continue;
    out.set(full.slice(SRC_ROOT.length), readFileSync(full, "utf-8"));
  }
  return out;
}

const sources = collectSources(SRC_ROOT);

const SECTION_COMPONENTS = [
  "StorageSection.svelte",
  "AppearanceSection.svelte",
  "ReadingSection.svelte",
  "AppSection.svelte",
  "PrivacySection.svelte",
  "AccountSection.svelte",
] as const;

const SETTINGS_DIR = "routes/(application)/settings/";

const HEAVY_STATIC_IMPORT =
  /import\s+(?:[A-Za-z0-9_$ {},*]*from\s*)?["'](?:bits-ui(?:\/[^"']*)?|@fontsource\/[^"']+|chart\.js|echarts|d3(?:-[^"']*)?|three(?:\/[^"']*)?)["']/u;

describe("settings route chunk isolation", () => {
  it("section components are referenced only from inside the settings route", () => {
    const outside = [...sources].filter(
      ([path, src]) =>
        !path.includes(SETTINGS_DIR) &&
        !path.includes("__tests__") &&
        SECTION_COMPONENTS.some((name) => src.includes(name)),
    );
    expect(
      outside.map(([path]) => path),
      "settings section components may only be imported by the settings route",
    ).toEqual([]);
  });

  function mustSource(suffix: string): string {
    const entry = [...sources].find(([path]) => path.endsWith(suffix));
    if (!entry) throw new Error(`${suffix} should exist`);
    return entry[1];
  }

  it("the settings shell statically imports every section (route-chunk contract, not per-section loaders)", () => {
    const pageSrc = mustSource(`${SETTINGS_DIR}+page.svelte`);
    for (const name of SECTION_COMPONENTS) {
      expect(pageSrc, `+page.svelte must keep importing ${name} statically`).toMatch(
        new RegExp(`import\\s+\\w+\\s+from\\s+"\\./_components/${name}"`, "u"),
      );
    }
  });

  it("settings route files carry no static heavy-package imports", () => {
    const offenders = [...sources]
      .filter(([path]) => path.includes(SETTINGS_DIR))
      .filter(([, src]) => HEAVY_STATIC_IMPORT.test(src))
      .map(([path]) => path);
    expect(
      offenders,
      "heavy packages (bits-ui, @fontsource files, chart libs) may only reach the settings route via dynamic import",
    ).toEqual([]);
  });

  it("shared chrome and the reader tweaks panel never import settings modules", () => {
    const chromePaths = [
      "lib/components/nav/Nav.svelte",
      "lib/components/tweaks/Tweaks.svelte",
      "routes/+layout.svelte",
      "routes/(marketing)/+layout.svelte",
    ];
    for (const suffix of chromePaths) {
      const src = mustSource(suffix);
      expect(src, `${suffix} must not statically import a settings route module`).not.toMatch(
        /import[^"']*["'][^"']*app\/settings/,
      );
      expect(src, `${suffix} must not dynamically import a settings route module`).not.toMatch(
        /import\([^)]*app\/settings/,
      );
    }
  });

  it("the settings page resolves copy through the resolver, never raw paraglide", () => {
    const pageSrc = mustSource(`${SETTINGS_DIR}+page.svelte`);
    expect(pageSrc).toContain("getSettingsCopy");
    expect(pageSrc).not.toContain("#lib/paraglide");
    expect(pageSrc).not.toContain("messages.js");
  });

  it("the settings route never contributes a prerendered reader __data.json", () => {
    const settingsFiles = [...sources.keys()].filter((path) => path.includes(SETTINGS_DIR));
    expect(settingsFiles, "expected the settings route tree to be present").not.toEqual([]);
    expect(
      settingsFiles.filter((path) => path.endsWith("+page.server.ts")),
      "settings route must have no +page.server.ts",
    ).toEqual([]);
    expect(
      settingsFiles.filter(
        (path) => path.endsWith("+page.ts") && /export\s+(?:async\s+)?function\s+load/u.test(sources.get(path) ?? ""),
      ),
      "settings +page.ts must stay a pure route-option module",
    ).toEqual([]);
    const pageOptionsSrc = mustSource(`${SETTINGS_DIR}+page.ts`);
    expect(pageOptionsSrc).toContain("prerender = false");
  });
});

describe("settings storage delete-flow guards", () => {
  const mustComponent = (name: string): string => {
    const entry = [...sources].find(([path]) => path.endsWith(`${SETTINGS_DIR}_components/${name}`));
    if (!entry) throw new Error(`${name} should exist`);
    return entry[1];
  };

  it("row confirm keeps the Escape guard and a single live announcer", () => {
    const rowSrc = mustComponent("StorageArtifactRow.svelte");
    expect(rowSrc).toContain("onkeydown={onKeydown}");
    expect(rowSrc).toContain('event.key === "Escape"');
    expect(rowSrc).toContain("event.stopPropagation()");
    expect(rowSrc).toContain('aria-live="polite"');
    expect(rowSrc.match(/aria-live="polite"/gu)?.length ?? 0).toBe(1);
  });

  it("delete outcomes map to distinct copy keys", () => {
    const rowSrc = mustComponent("StorageArtifactRow.svelte");
    expect(rowSrc).toContain('if (outcome === "arabic") errorText = copy.arabicError');
    expect(rowSrc).toContain('else if (outcome === "busy") errorText = copy.busyError');
    expect(rowSrc).toContain("copy.error");
  });

  it("remove-all surfaces worker refusals instead of a bare freed summary", () => {
    const sectionSrc = mustComponent("StorageSection.svelte");
    expect(sectionSrc).toContain("result.failures");
    expect(sectionSrc).toContain("copy.busyError");
  });

  it("section-level remove-all confirm keeps the Escape guard and focus cycle", () => {
    const sectionSrc = mustComponent("StorageSection.svelte");
    expect(sectionSrc).toContain("onkeydown={onKeydown}");
    expect(sectionSrc).toContain('event.key === "Escape"');
    expect(sectionSrc).toContain("event.stopPropagation()");
    expect(sectionSrc).toContain("refocusRemoveAll = true");
    expect(sectionSrc).toContain("confirmAllButton.focus()");
    expect(sectionSrc).toContain("removeAllButton.focus()");
    expect(sectionSrc).toContain("copy.removed(artifactName(artifactId))");
    expect(sectionSrc).toContain("downloadsHeading?.focus()");
    expect(sectionSrc).toContain("disabled={!hasController || clearingPages}");
  });

  it("the in-use guard pins stacked translation ids", () => {
    const sectionSrc = mustComponent("StorageSection.svelte");
    expect(sectionSrc).toContain("new Set(stackedTranslations.ids)");
    expect(sectionSrc).toContain("inUse={inUseIds.has(artifact.id)}");
    const rowSrc = mustComponent("StorageArtifactRow.svelte");
    expect(rowSrc).toContain("disabled={inUse}");
  });
});

describe("settings URL param suppression", () => {
  it("the app layout keeps reader ?mode/?more replaceState off /settings and /search", () => {
    const layout = [...sources].find(([path]) => path.endsWith("(application)/+layout.svelte"));
    if (!layout) throw new Error("(application)/+layout.svelte should exist");
    const src = layout[1];
    expect(src).toContain('endsWith("/settings")');
    expect(src).toContain('endsWith("/search")');
    expect(src).not.toContain("onSettingsRoute");
    expect(
      src.match(/if \(isNonReaderAppRoute\) return;/gu)?.length ?? 0,
      "both the ?mode and ?more effects must keep their non-reader-route early return",
    ).toBe(2);
    expect(src).toContain('if (pathname === "/bookmarks" || pathname === "/yours") {');
    expect(src).toContain('return locale === "en" ? "/surah" : "/ar/surah";');
    expect(src).toContain('if (pathname === "/search" || pathname === "/settings" || pathname === "/downloads") {');
    expect(src).toContain('return locale === "en" ? pathname : `/ar${pathname}`;');
  });
});
