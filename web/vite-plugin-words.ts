import { existsSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { loadEnv, type Plugin } from "vite";

import { QuranDataEnvironment, resolveQuranDataEnvironment } from "./src/lib/quran/environment.ts";
import {
  ALIGNED_READER_SOURCES,
  WORD_DATA_PREFIX,
  enabledMeaningSources,
  wordDataPath,
  type WordRow,
} from "./src/lib/quran/words/meaning-sources.ts";
import type { MeaningSource } from "./src/lib/quran/words/types.ts";

const WEB_ROOT = path.dirname(fileURLToPath(import.meta.url));
const WORD_DB_DIR = path.resolve(WEB_ROOT, "..", "db", "quran", "words");
const DATA_URL = new RegExp(`^/${WORD_DATA_PREFIX}([a-z.]+)/([a-z-]+)/([0-9]{1,3})\\.json$`, "u");

function databasePath(source: MeaningSource): string {
  return path.join(WORD_DB_DIR, `${source.id}.sqlite`);
}

async function surahFiles(source: MeaningSource, readerSource: string): Promise<ReadonlyMap<number, string>> {
  const { DatabaseSync } = await import("node:sqlite");
  const database = new DatabaseSync(databasePath(source), { readOnly: true });
  try {
    const rows = database
      .prepare("SELECT sura, aya, token, arabic, meaning FROM words WHERE reader_source = ? ORDER BY sura, aya, token")
      .all(readerSource) as unknown as { sura: number; aya: number; token: number; arabic: string; meaning: string }[];
    const surahs = new Map<number, Record<string, WordRow[]>>();
    for (const row of rows) {
      let surah = surahs.get(row.sura);
      if (surah === undefined) surahs.set(row.sura, (surah = {}));
      (surah[row.aya] ??= []).push([row.token, row.arabic, row.meaning]);
    }
    return new Map([...surahs].map(([surah, file]) => [surah, JSON.stringify(file)]));
  } finally {
    database.close();
  }
}

export function quranWords(): Plugin {
  let environment: QuranDataEnvironment = QuranDataEnvironment.Production;
  function sources(): readonly MeaningSource[] {
    return enabledMeaningSources(environment === QuranDataEnvironment.Production);
  }
  return {
    name: "easyquran:quran-words",
    config(userConfig, { command, mode }) {
      const env = loadEnv(mode, userConfig.root ?? WEB_ROOT, "PUBLIC_");
      environment = resolveQuranDataEnvironment(
        process.env.PUBLIC_ENV ?? env.PUBLIC_ENV,
        command === "serve" ? QuranDataEnvironment.Local : QuranDataEnvironment.Production,
      );
      return { define: { __WORD_MEANINGS__: JSON.stringify(sources().length > 0) } };
    },
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        if (environment !== QuranDataEnvironment.Local || !req.url) return next();
        const match = DATA_URL.exec(new URL(req.url, "http://vite.local").pathname);
        if (match === null) return next();
        const [, id, readerSource = "", surah] = match;
        const source = sources().find((entry) => entry.id === id);
        if (source === undefined || !existsSync(databasePath(source))) return next();
        surahFiles(source, readerSource).then((files) => {
          const body = files.get(Number(surah));
          if (body === undefined) return next();
          res.statusCode = 200;
          res.setHeader("Content-Type", "application/json; charset=utf-8");
          res.setHeader("Cache-Control", "no-store");
          res.end(body);
        }, next);
      });
    },
    async generateBundle() {
      for (const source of sources()) {
        if (!existsSync(databasePath(source))) {
          if (environment !== QuranDataEnvironment.Production) continue;
          this.error(`${source.id} is production-enabled but ${databasePath(source)} is missing`);
        }
        for (const readerSource of ALIGNED_READER_SOURCES) {
          for (const [surah, body] of await surahFiles(source, readerSource)) {
            this.emitFile({ type: "asset", fileName: wordDataPath(source.id, readerSource, surah), source: body });
          }
        }
      }
    },
  };
}
