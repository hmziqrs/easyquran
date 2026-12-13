import { computed, platform, signal, windowSize } from "nsh";
import { createNavStack, type NavStackState } from "nsh/base";
import { EqRoutes } from "eq-native";

export type TabId = "home" | "read" | "bookmarks" | "search" | "settings";

export interface TabSpec {
  id: TabId;
  root: string;
  labelKey: string;
  fallback: string;
  symbol: string;
  selectedSymbol: string;
}

const READ_ROOT = EqRoutes.surahPath(1) ?? "/al-fatihah";

export const TABS: readonly TabSpec[] = [
  { id: "home", root: "/", labelKey: "reader_seo_home", fallback: "Home", symbol: "house", selectedSymbol: "house.fill" },
  { id: "read", root: READ_ROOT, labelKey: "native_route_read", fallback: "Read", symbol: "book", selectedSymbol: "book.fill" },
  { id: "bookmarks", root: "/bookmarks", labelKey: "nav_bookmarks", fallback: "Bookmarks", symbol: "bookmark", selectedSymbol: "bookmark.fill" },
  { id: "search", root: "/search", labelKey: "nav_search_page", fallback: "Search", symbol: "magnifyingglass", selectedSymbol: "magnifyingglass" },
  { id: "settings", root: "/settings", labelKey: "nav_settings", fallback: "Settings", symbol: "gearshape", selectedSymbol: "gearshape.fill" },
];

const HOME = "/";

function makeTabStacks(): Record<TabId, NavStackState<string>> {
  return {
    home: createNavStack<string>(["/"]),
    read: createNavStack<string>([READ_ROOT]),
    bookmarks: createNavStack<string>(["/bookmarks"]),
    search: createNavStack<string>(["/search"]),
    settings: createNavStack<string>(["/settings"]),
  };
}

export const tabStacks = makeTabStacks();
export const desktopStack = createNavStack<string>([HOME]);

export type LayoutTier = "mobile" | "tablet" | "desktop";

export const TABLET_MIN = 700;
export const DESKTOP_MIN = 1040;

const activeTabSignal = signal<TabId>("home");
const pinnedSidebarSignal = signal(true);
const drawerOpenSignal = signal(false);

function tierFor(width: number): LayoutTier {
  if (width < TABLET_MIN) return "mobile";
  if (width < DESKTOP_MIN) return "tablet";
  return "desktop";
}

export const layoutTier = computed<LayoutTier>(() => tierFor(windowSize().width));

export const isDesktopLayout = computed(() => layoutTier() !== "mobile");

export const isDesktopTier = computed(() => layoutTier() === "desktop");

export const isTabletTier = computed(() => layoutTier() === "tablet");

export const hostIsDesktop = platform.desktop;

export function activeTab(): TabId {
  return activeTabSignal();
}

export function tabSpec(id: TabId): TabSpec {
  const found = TABS.find((tab) => tab.id === id);
  if (found === undefined) throw new Error(`unknown tab ${id}`);
  return found;
}

export function tabIndex(id: TabId): number {
  return TABS.findIndex((tab) => tab.id === id);
}

export function activeStack(): NavStackState<string> {
  if (isDesktopLayout()) return desktopStack;
  return tabStacks[activeTabSignal()];
}

export const currentRoute = computed(() => activeStack().routes().at(-1) ?? HOME);

export const stackDepth = computed(() => activeStack().routes().length);

export function activeTabHidesBar(): boolean {
  return tabStacks[activeTabSignal()].routes().length > 1;
}

export function sidebarOpen(): boolean {
  if (isTabletTier()) return drawerOpenSignal();
  return pinnedSidebarSignal();
}

export function drawerOpen(): boolean {
  return isTabletTier() && drawerOpenSignal();
}

export function closeDrawer(): void {
  drawerOpenSignal.set(false);
}

export function toggleSidebar(): void {
  if (isTabletTier()) {
    drawerOpenSignal.update((open) => !open);
    return;
  }
  pinnedSidebarSignal.update((open) => !open);
}

export function canonicalPath(path: string): string {
  const trimmed = path.trim();
  if (trimmed === "" || trimmed === HOME) return HOME;
  let bare = trimmed.split("#")[0] ?? trimmed;
  bare = bare.split("?")[0] ?? bare;
  if (!bare.startsWith("/")) bare = `/${bare}`;
  while (bare.length > 1 && bare.endsWith("/")) bare = bare.slice(0, -1);
  const parsed = EqRoutes.parsePath(bare);
  if (parsed === null) return bare;
  return EqRoutes.format(parsed) ?? bare;
}

export function tabForRoot(path: string): TabId | null {
  const match = TABS.find((tab) => tab.id !== "read" && tab.root === path);
  if (match === undefined) return null;
  return match.id;
}

export function selectTab(id: TabId): void {
  if (id === activeTabSignal()) {
    tabStacks[id].popToRoot();
    return;
  }
  activeTabSignal.set(id);
}

function pushOnto(stack: NavStackState<string>, target: string): void {
  if (stack.routes().at(-1) === target) return;
  stack.push(target);
}

export function openRoute(path: string): void {
  const target = canonicalPath(path);
  drawerOpenSignal.set(false);
  if (isDesktopLayout()) {
    if (target === HOME) {
      desktopStack.popToRoot();
      return;
    }
    if (tabForRoot(target) !== null) {
      desktopStack.setRoutes([HOME, target]);
      return;
    }
    pushOnto(desktopStack, target);
    return;
  }
  const tab = tabForRoot(target);
  if (tab !== null) {
    activeTabSignal.set(tab);
    tabStacks[tab].popToRoot();
    return;
  }
  pushOnto(tabStacks[activeTabSignal()], target);
}

export function replaceRoute(path: string): void {
  const stack = activeStack();
  if (stack.routes().length <= 1) {
    openRoute(path);
    return;
  }
  stack.replace(canonicalPath(path));
}

export function popRoute(): boolean {
  const stack = activeStack();
  if (stack.routes().length <= 1) return false;
  stack.pop();
  return true;
}

export function popToRoot(): void {
  activeStack().popToRoot();
}
