import { expect, open, test } from "nsh/test";

const FIXTURE = "../app/features/browse/BrowseFixture.tsx";

function caption(text: string): string {
  return `text:${text.toUpperCase()}`;
}

test("browse segments swap the list in place without pushing a route", async () => {
  const app = await open(FIXTURE, { platform: "android" });
  await app.waitFor(caption("114 surahs"));
  expect(app.shows("text:depth:1")).toBe(true);

  await app.press("text:Juz");
  await app.waitFor(caption("30 ajzāʼ"));
  expect(app.shows("text:Juz 1")).toBe(true);
  expect(app.shows("text:depth:1")).toBe(true);

  await app.press("text:Pages");
  await app.waitFor(caption("604 pages"));
  expect(app.shows("text:Page 1")).toBe(true);
  expect(app.shows("text:depth:1")).toBe(true);

  await app.press("text:Hizb");
  await app.waitFor(caption("60 ahzab"));
  expect(app.shows("text:Hizb 1")).toBe(true);
  expect(app.shows("text:depth:1")).toBe(true);
});

test("a browse row opens the reader as a pushed route", async () => {
  const app = await open(FIXTURE, { platform: "android" });
  await app.waitFor(caption("114 surahs"));
  await app.press("id:browse-row-surah:1");
  await app.waitFor("text:depth:2");
});
