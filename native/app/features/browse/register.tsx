import { registerScreen, type ScreenContext, type ScreenEntry } from "../../shell/screenRegistry";
import { tr } from "../../stores/app";
import { AzkarIndex } from "../azkar/AzkarIndex";
import { AzkarItem } from "../azkar/AzkarItem";
import { snippetFor } from "../azkar/snippets";
import { DailyAyahScreen } from "../home/DailyAyahScreen";
import { HomeScreen } from "../home/HomeScreen";
import { SearchScreen } from "../search/SearchScreen";
import { BrowseIndex, type BrowseTab } from "./BrowseIndex";

const BROWSE_PATHS: Readonly<Record<string, BrowseTab>> = {
  "/surah": "surah",
  "/juz": "juz",
  "/pages": "page",
};

function exact(path: string): (ctx: ScreenContext) => boolean {
  return (ctx) => ctx.path === path;
}

function zikrSlug(ctx: ScreenContext): string | null {
  if (ctx.link?.kind !== "zikr") return null;
  return ctx.link.slug ?? null;
}

function zikrTitle(ctx: ScreenContext): string {
  const slug = zikrSlug(ctx);
  const fallback = tr("native_route_azkar", "Azkar");
  if (slug === null) return fallback;
  return snippetFor(slug)?.title ?? fallback;
}

const SCREENS: readonly ScreenEntry[] = [
  {
    id: "home",
    match: exact("/"),
    title: () => tr("reader_seo_home", "Home"),
    render: () => <HomeScreen />,
  },
  {
    id: "browse",
    match: (ctx) => BROWSE_PATHS[ctx.path] !== undefined,
    title: () => tr("reader_browse", "Browse"),
    render: (ctx) => <BrowseIndex initial={BROWSE_PATHS[ctx.path]} />,
  },
  {
    id: "search",
    match: (ctx) => ctx.path === "/search" || ctx.path.startsWith("/search/"),
    title: () => tr("search_title", "Search"),
    render: () => <SearchScreen />,
  },
  {
    id: "azkar",
    match: exact("/azkar"),
    title: () => tr("native_route_azkar", "Azkar"),
    render: () => <AzkarIndex />,
  },
  {
    id: "zikr",
    match: (ctx) => zikrSlug(ctx) !== null,
    title: zikrTitle,
    render: (ctx) => <AzkarItem slug={zikrSlug(ctx) ?? ""} sourceId={ctx.link?.sourceId ?? null} />,
  },
  {
    id: "daily-ayah",
    match: exact("/daily-ayah"),
    title: () => tr("daily_ayah_heading", "Ayah of the day"),
    render: () => <DailyAyahScreen />,
  },
];

export function registerBrowseScreens(): () => void {
  const unregister = SCREENS.map((entry) => registerScreen(entry));
  return () => {
    for (const undo of unregister) undo();
  };
}
