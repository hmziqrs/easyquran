import { expect, open, test, type App } from "nsh/test";

const HARNESS = "../app/features/bookmarks/LibraryHarness.tsx";

function showsText(app: App, part: string): boolean {
  return app.texts().some((text) => text.includes(part));
}

async function until(app: App, part: string, shown = true): Promise<void> {
  await app.waitUntil(() => showsText(app, part) === shown, { timeout: 8000 });
}

async function openLibrary(): Promise<App> {
  const app = await open(HARNESS, { platform: "android" });
  await until(app, "2:255");
  return app;
}

test("removed bookmark comes back on Undo", async () => {
  const app = await openLibrary();
  await app.press("id:bookmark-menu-2-255");
  await app.press("text:Remove");
  await until(app, "2:255", false);
  await app.waitFor("text:Remove", { state: "gone", timeout: 3000 });
  await app.waitFor("text:Undo");
  await app.press("text:Undo");
  await until(app, "2:255");
});

test("deleted folder comes back on Undo", async () => {
  const app = await openLibrary();
  app.onDialog((dialog) => dialog.buttons.find((label) => label === "Delete folder") ?? null);
  await app.press("text:Study");
  await app.press("id:folder-menu");
  await app.press("text:Delete folder");
  await until(app, "Study", false);
  await app.waitFor("text:Delete folder", { state: "gone", timeout: 3000 });
  await app.press("text:Undo");
  await until(app, "Study");
  await until(app, "2:255");
});

test("deleted note comes back on Undo", async () => {
  const app = await openLibrary();
  await app.press("id:library-notes");
  await until(app, "a note on guidance");
  await app.press("id:note-menu-1:5");
  await app.press("text:Delete");
  await until(app, "a note on guidance", false);
  await app.waitFor("text:Open verse", { state: "gone", timeout: 3000 });
  await app.press("text:Undo");
  await until(app, "a note on guidance");
});

test("dismissed thread moves to history, and Clear all comes back on Undo", async () => {
  const app = await openLibrary();
  await app.press("id:library-history");
  await app.waitFor("id:thread-menu-open-18-10", { timeout: 8000 });
  await app.press("id:thread-menu-open-18-10");
  await app.press("text:Remove from Continue");
  await app.waitFor("text:Remove from Continue", { state: "gone", timeout: 3000 });
  await app.waitFor("id:thread-menu-past-18-10", { timeout: 8000 });
  app.onDialog((dialog) => dialog.buttons.find((label) => label === "Clear all") ?? null);
  await app.press("id:history-clear");
  await app.waitFor("id:thread-menu-past-18-10", { state: "gone", timeout: 8000 });
  await app.press("text:Undo");
  await app.waitFor("id:thread-menu-past-18-10", { timeout: 8000 });
  expect(app.shows("id:thread-menu-open-18-10")).toBe(false);
});
