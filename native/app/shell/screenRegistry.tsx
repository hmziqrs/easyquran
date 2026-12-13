import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { EqRoutes, type ParsedLink } from "eq-native";
import { tr } from "../stores/app";

export interface ScreenContext {
  path: string;
  link: ParsedLink | null;
}

export interface ScreenEntry {
  id: string;
  match: (ctx: ScreenContext) => boolean;
  title: (ctx: ScreenContext) => string;
  render: (ctx: ScreenContext) => JSX.Element;
}

const entries: ScreenEntry[] = [];

export function registerScreen(entry: ScreenEntry): () => void {
  const existing = entries.findIndex((known) => known.id === entry.id);
  if (existing >= 0) entries.splice(existing, 1);
  entries.unshift(entry);
  return () => {
    const at = entries.indexOf(entry);
    if (at >= 0) entries.splice(at, 1);
  };
}

export function screenContext(path: string): ScreenContext {
  return { path, link: EqRoutes.parsePath(path) };
}

function find(ctx: ScreenContext): ScreenEntry {
  return entries.find((entry) => entry.match(ctx)) ?? notFound;
}

export function renderScreen(path: string): JSX.Element {
  const ctx = screenContext(path);
  return find(ctx).render(ctx);
}

export function screenTitle(path: string): string {
  const ctx = screenContext(path);
  return find(ctx).title(ctx);
}

function Placeholder(props: { title: string; detail: string }): JSX.Element {
  return (
    <View class="flex-1 items-center justify-center gap-2 bg-background p-6">
      <Text class="text-xl font-semibold text-foreground">{props.title}</Text>
      <Text class="text-sm text-muted-foreground">{props.detail}</Text>
    </View>
  );
}

function exact(path: string): (ctx: ScreenContext) => boolean {
  return (ctx) => ctx.path === path;
}

function prefixed(path: string): (ctx: ScreenContext) => boolean {
  return (ctx) => ctx.path === path || ctx.path.startsWith(`${path}/`);
}

function staticScreen(id: string, match: (ctx: ScreenContext) => boolean, key: string, fallback: string): ScreenEntry {
  return {
    id,
    match,
    title: () => tr(key, fallback),
    render: (ctx) => <Placeholder title={tr(key, fallback)} detail={ctx.path} />,
  };
}

function readerTitle(ctx: ScreenContext): string {
  const reader = ctx.link?.reader;
  if (reader === null || reader === undefined) return tr("native_route_reader", "Reader");
  return `${tr("native_route_reader", "Reader")} ${reader.kind} ${reader.number}`;
}

const notFound = staticScreen("not-found", () => true, "native_route_not_found", "Not found");

const defaults: ScreenEntry[] = [
  staticScreen("home", exact("/"), "reader_seo_home", "Home"),
  staticScreen("bookmarks", prefixed("/bookmarks"), "nav_bookmarks", "Bookmarks"),
  staticScreen("search", prefixed("/search"), "nav_search_page", "Search"),
  staticScreen("settings", prefixed("/settings"), "nav_settings", "Settings"),
  {
    id: "reader",
    match: (ctx) => ctx.link?.kind === "reader",
    title: readerTitle,
    render: (ctx) => <Placeholder title={readerTitle(ctx)} detail={ctx.path} />,
  },
];

for (const entry of defaults) entries.push(entry);
