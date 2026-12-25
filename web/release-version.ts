import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import { changelogSummary } from "@hmziqrs/brand-core/changelog";

export function releaseVersion(): string {
  const { latest } = changelogSummary(readFileSync(resolve(import.meta.dirname, "../CHANGELOG.md"), "utf8"));
  if (!latest) throw new Error("CHANGELOG.md has no released version");
  return latest.v;
}
