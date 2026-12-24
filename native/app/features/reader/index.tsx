import { registerScreen, type ScreenContext } from "../../shell/screenRegistry";
import { tr } from "../../stores/app";
import { DownloadsScreen } from "../downloads";
import { surahInfo, trArgs } from "./data";
import { ReaderScreen } from "./ReaderScreen";

export { AudioDock } from "../audio";
export { ReaderScreen } from "./ReaderScreen";
export { DownloadsScreen } from "../downloads";

const SCOPE_TITLES: Record<string, { key: string; fallback: string }> = {
  page: { key: "reader_page_item", fallback: "Page {n}" },
  juz: { key: "reader_juz_item", fallback: "Juz {n}" },
  hizb: { key: "reader_hizb_item", fallback: "Hizb {n}" },
};

function readerTitle(ctx: ScreenContext): string {
  const reader = ctx.link?.reader;
  if (reader === null || reader === undefined) return tr("native_route_reader", "Reader");
  if (reader.kind === "surah") return surahInfo(reader.number)?.transliteration ?? String(reader.number);
  const spec = SCOPE_TITLES[reader.kind];
  if (spec === undefined) return tr("native_route_reader", "Reader");
  return trArgs(spec.key, spec.fallback, { n: reader.number, number: reader.number, page: reader.number, juz: reader.number, hizb: reader.number });
}

export function isDownloadsPath(ctx: ScreenContext): boolean {
  if (ctx.path === "/downloads") return true;
  return ctx.link?.kind === "page" && ctx.link.page === "downloads";
}

export function registerReaderScreens(): () => void {
  const disposers = [
    registerScreen({
      id: "downloads",
      match: isDownloadsPath,
      title: () => tr("downloads_title", "Downloads"),
      render: () => <DownloadsScreen />,
    }),
    registerScreen({
      id: "reader",
      match: (ctx) => ctx.link?.kind === "reader" && ctx.link.reader !== null && ctx.link.reader !== undefined,
      title: readerTitle,
      render: (ctx) => {
        const reader = ctx.link?.reader;
        if (reader === null || reader === undefined) return <DownloadsScreen />;
        return <ReaderScreen route={reader} path={ctx.path} />;
      },
    }),
  ];
  return () => {
    for (const dispose of disposers) dispose();
  };
}
