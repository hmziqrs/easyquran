import { execFileSync } from "node:child_process";
import path from "node:path";

import { releaseVersion } from "#root/release-version.js";

const ROOT = path.resolve(import.meta.dirname, "../..");
const SHIPPED = ["web/src", "web/static", "web/messages"];
const TEST_FILE = /\/__tests__\/|\.(?:test|spec)\.[a-z]+$|\/test-setup\.ts$/u;

function git(...args: string[]): string {
  return execFileSync("git", args, { cwd: ROOT, encoding: "utf8", maxBuffer: 32 * 1024 * 1024 }).trim();
}

function shippedChangesSince(commit: string): string[] {
  return git("diff", "--name-only", commit, "--", ...SHIPPED)
    .split("\n")
    .filter((file) => file !== "" && !TEST_FILE.test(file));
}

function problem(version: string): string | null {
  if (git("rev-parse", "--is-shallow-repository") === "true") {
    return "this check needs full git history (actions/checkout fetch-depth: 0).";
  }
  const [introduced] = git("log", "--reverse", "--format=%H", `-S## [${version}]`, "--", "CHANGELOG.md").split("\n");
  if (!introduced) return null;
  const changed = shippedChangesSince(introduced);
  if (changed.length === 0) return null;
  return [
    `web files changed after release ${version} (commit ${introduced.slice(0, 8)}).`,
    "Add a new release entry above it in CHANGELOG.md.",
    ...changed.slice(0, 20).map((file) => `  ${file}`),
    ...(changed.length > 20 ? [`  and ${changed.length - 20} more`] : []),
  ].join("\n");
}

const failure = problem(releaseVersion());
if (failure) {
  console.error(`release version: ${failure}`);
  process.exit(1);
}
console.log("release version: ok");
