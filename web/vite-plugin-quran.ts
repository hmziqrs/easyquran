import { createReadStream, existsSync, readFileSync, statSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import type { Plugin } from "vite";

import { TRANSLATIONS } from "./src/lib/data/translations.ts";
import { QuranDataEnvironment, resolveQuranDataEnvironment } from "./src/lib/quran/environment.ts";
import { registeredSourceProfiles } from "./src/lib/quran/view/source-profiles.ts";
import { quranWords } from "./vite-plugin-words.ts";

const WEB_ROOT = path.dirname(fileURLToPath(import.meta.url));
const LOCAL_ARTIFACT_PREFIX = "/_quran/";
const LOCAL_TRANSLATION_DIR = "db/quran/translations";
function artifactEntry(artifactPath: string, localPath: string): [string, string] {
  return [artifactPath, localPath];
}
const LOCAL_ARTIFACT_ENTRIES: [string, string][] = [
  ...registeredSourceProfiles().map((profile) =>
    artifactEntry(profile.artifact.r2Path, path.resolve(WEB_ROOT, "..", profile.artifact.repositoryPath)),
  ),
  ...TRANSLATIONS.map((translation) => {
    return artifactEntry(
      translation.artifactPath,
      path.resolve(WEB_ROOT, "..", LOCAL_TRANSLATION_DIR, translation.filePath),
    );
  }),
];

const LOCAL_ARTIFACTS = new Map<string, string>(LOCAL_ARTIFACT_ENTRIES);

function localArtifactPath(rawUrl: string): string | undefined {
  try {
    const pathname = new URL(rawUrl, "http://vite.local").pathname;
    if (!pathname.startsWith(LOCAL_ARTIFACT_PREFIX)) return undefined;
    return LOCAL_ARTIFACTS.get(decodeURIComponent(pathname.slice(LOCAL_ARTIFACT_PREFIX.length)));
  } catch {
    return undefined;
  }
}

export function quranArtifacts(): Plugin[] {
  return [artifacts(), quranWords()];
}

function artifacts(): Plugin {
  let dataEnvironment: QuranDataEnvironment = QuranDataEnvironment.Production;
  return {
    name: "easyquran:quran-artifacts",
    enforce: "pre",
    configResolved(config) {
      const rawEnv = process.env.PUBLIC_ENV ?? config.env.PUBLIC_ENV;
      dataEnvironment = resolveQuranDataEnvironment(
        typeof rawEnv === "string" ? rawEnv : undefined,
        config.command === "serve" ? QuranDataEnvironment.Local : QuranDataEnvironment.Production,
      );
    },
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        if (dataEnvironment !== QuranDataEnvironment.Local || !req.url) return next();
        const localPath = localArtifactPath(req.url);
        if (!localPath || !existsSync(localPath)) return next();

        const size = statSync(localPath).size;
        res.statusCode = 200;
        res.setHeader("Content-Type", "application/vnd.sqlite3");
        res.setHeader("Content-Length", size);
        res.setHeader("Cache-Control", "no-store");
        createReadStream(localPath).on("error", next).pipe(res);
      });
    },
    generateBundle() {
      if (dataEnvironment !== QuranDataEnvironment.Local) return;
      for (const [artifactPath, localPath] of LOCAL_ARTIFACTS) {
        if (!artifactPath.startsWith("tanzil/arabic/")) continue;
        this.emitFile({
          type: "asset",
          fileName: `${LOCAL_ARTIFACT_PREFIX.slice(1)}${artifactPath}`,
          source: readFileSync(localPath),
        });
      }
    },
  };
}
