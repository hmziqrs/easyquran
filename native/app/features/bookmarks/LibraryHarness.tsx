import { mount, signal } from "nsh";
import { Window } from "nsh/desktop";

import { openRoute } from "../../shell/router";
import { Shell } from "../../shell/Shell";
import { bootstrap, getSync, PlatformStore } from "../../stores/app";
import { applyAppearance } from "../../theme";
import { BOOKMARKS_PATH, registerLibraryScreens } from "./index";
import { parseFolder } from "./library";

const ready = signal(false);

async function seed(): Promise<void> {
  await bootstrap();
  const sync = getSync();
  const folder = parseFolder(await sync.createFolder("Study"));
  await sync.setInFolder(2, 255, folder.id, true);
  sync.setNote(1, 5, "a note on guidance", null);
  await sync.enter({ scope: "surah:18", surah: 18, ayah: 10 }, { origin: "index" });
  await sync.cursor(18, 10);
  await sync.noteRead(18, 10);
}

applyAppearance();
registerLibraryScreens();
seed().then(
  () => {
    ready.set(true);
    openRoute(BOOKMARKS_PATH);
  },
  (error: unknown) => {
    PlatformStore.report(error);
    ready.set(true);
  },
);
mount(() => (
  <Window id="main">
    <If when={ready()}>
      <Shell />
    </If>
  </Window>
));
