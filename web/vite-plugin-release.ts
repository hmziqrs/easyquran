import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import { changelogSummary } from "@hmziqrs/brand-core/changelog";
import type { Plugin } from "vite";

function latestVersion(): string {
  const { latest } = changelogSummary(readFileSync(resolve(import.meta.dirname, "../CHANGELOG.md"), "utf8"));
  if (!latest) throw new Error("CHANGELOG.md has no released version");
  return latest.v;
}

export function releaseVersion(): Plugin {
  return {
    name: "easyquran:release-version",
    config: () => ({ define: { __RELEASE_VERSION__: JSON.stringify(latestVersion()) } }),
  };
}
