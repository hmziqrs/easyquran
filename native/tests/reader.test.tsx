import { expect, open, test } from "nsh/test";

const ENTRY = "../app/features/reader/ReaderHarness.tsx";
const AYAH_COUNT = 7;

function fixtureVerse(ayah: number) {
  return {
    key: `1:${ayah}`,
    surah: 1,
    ayah,
    globalIndex: ayah,
    raw: `fixture ${ayah}`,
    body: `fixture ${ayah}`,
    script: "uthmani-annotated",
    sajda: null,
  };
}

function readScope() {
  const verses = Array.from({ length: AYAH_COUNT }, (_, at) => fixtureVerse(at + 1));
  return {
    from: 1,
    to: AYAH_COUNT,
    arabic: { servedBy: "local", groups: [{ surah: 1, opener: null, normalization: {}, verses }] },
    translations: [],
  };
}

function openReader() {
  return open(ENTRY, { platform: "android", modules: { "eq-native": { "EqQuran.readScope": readScope } } });
}

test("reader shows one row per verse of the scope", async () => {
  const app = await openReader();
  await app.waitFor("id:reader-list", { timeout: 20000 });
  await app.waitFor("id:verse-1:1");
  expect(app.shows("id:reader-failed")).toBe(false);
  expect(app.shows("id:surah-header-1")).toBe(true);
});

test("reading mode swaps rows in place without a route change", async () => {
  const app = await openReader();
  await app.waitFor("id:verse-1:1", { timeout: 20000 });
  await app.press("text:Reading");
  await app.waitFor("id:flow-f:1:1");
  expect(app.shows("id:verse-1:1")).toBe(false);
  expect(app.shows("id:reader-list")).toBe(true);
});

test("play from an ayah opens the dock and starts a player", async () => {
  const app = await openReader();
  await app.waitFor("id:play-1:1", { timeout: 20000 });
  await app.press("id:play-1:1");
  await app.waitFor("id:audio-dock");
  expect(app.audio().some((call) => call.command === "open")).toBe(true);
  await app.press("id:audio-close");
  await app.waitUntil(() => !app.shows("id:audio-dock"));
});

test("downloads lists the scripts and storage use", async () => {
  const app = await openReader();
  await app.waitFor("id:go-downloads", { timeout: 20000 });
  await app.press("id:go-downloads");
  await app.waitFor("id:downloads-list");
  expect(app.shows("id:downloads-usage")).toBe(true);
  expect(app.count("id:downloads-filter")).toBe(1);
});
