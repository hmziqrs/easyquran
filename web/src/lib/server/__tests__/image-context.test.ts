import { posix } from "node:path";

import { expect, it } from "vitest";

import dockerignore from "#root/../deploy/Dockerfile.web.dockerignore?raw";

const sources = import.meta.glob<string>(["/server.ts", "/src/lib/**/*.ts"], {
  query: "?raw",
  import: "default",
  eager: true,
});

const RELATIVE_IMPORT = /from "(\.{1,2}\/[^"]+)"/gu;

function runtimeModules(entry: string, seen = new Set<string>()): Set<string> {
  seen.add(entry);
  for (const [, specifier = ""] of sources[entry]?.matchAll(RELATIVE_IMPORT) ?? []) {
    const path = `${posix.join(posix.dirname(entry), specifier).replace(/\.ts$/u, "")}.ts`;
    if (!seen.has(path)) runtimeModules(path, seen);
  }
  return seen;
}

it("the web image ships every module server.ts imports", () => {
  const shipped = dockerignore.match(/^!web\/\S+\.ts$/gmu)?.map((line) => line.replace("!web", ""));
  expect(shipped?.toSorted()).toEqual([...runtimeModules("/server.ts")].toSorted());
});
