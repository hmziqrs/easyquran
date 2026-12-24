import type { JSX } from "nsh";
import { effect, keymap, platform, safeArea, signal, Scroll, Text, View } from "nsh";
import { Dialog } from "nsh/base";
import { currentWindow, isAvailable as desktopAvailable } from "nsh/desktop";
import { BackHandler, Icon, TabBar, type TabBarItem } from "nsh/mobile";
import { CommandBar, type CommandBarItem, KitGlassButton, KitMaterial, SoftEdges } from "eq-native";
import { Toggle } from "shadcn-nsh/toggle";
import { Command, type CommandItem } from "shadcn-nsh/command";
import { NavPage, NavStack, type NavPageSlot } from "shadcn-nsh/nav-stack";
import { Pressable } from "shadcn-nsh/pressable";
import { toast, Toaster } from "shadcn-nsh/toast";

import { bootstrap, onDeepLink, reportRoute, SyncStore, tr } from "../stores/app";
import { noteRoute, openThread, resumeTarget } from "../stores/entry";
import { isDark } from "../theme";
import { AudioDock } from "../features/audio";
import { pageTransition } from "../features/settings/prefs";
import { glyphSvg, NativeIconButton, type GlyphName } from "../ui";
import { redo, undo } from "../stores/undo";
import {
  activeTab,
  activeTabHidesBar,
  closeDrawer,
  currentRoute,
  desktopStack,
  drawerOpen,
  hostIsDesktop,
  isDesktopLayout,
  isDesktopTier,
  isTabletTier,
  openRoute,
  popRoute,
  selectTab,
  sidebarOpen,
  tabIndex,
  TABS,
  type TabSpec,
  tabStacks,
  toggleSidebar,
} from "./router";
import { renderScreen, screenTitle } from "./screenRegistry";

const TITLE_BAR = 52;
const SIDEBAR_WIDTH = 240;
const OVERLAY_SIDEBAR_WIDTH = 300;
const READING_MAX = 820;
const IS_MAC = platform.os === "macos";
const IS_IOS = platform.os === "ios";
const IS_ANDROID = platform.os === "android";
const ANDROID_HEADER = IS_ANDROID ? "bg-background text-foreground tint-foreground" : undefined;

const paletteOpen = signal(false);
const commandBarRequests = signal(0);

const TAB_GLYPHS: Record<TabSpec["id"], { rest: GlyphName; selected: GlyphName }> = {
  home: { rest: "house", selected: "house-fill" },
  read: { rest: "book", selected: "book-fill" },
  bookmarks: { rest: "bookmark", selected: "bookmark-fill" },
  search: { rest: "search", selected: "search" },
  settings: { rest: "gear", selected: "gear-fill" },
};

function sidebarKey(): string {
  // why: mod is Ctrl off Apple platforms, so ctrl+mod would bind Ctrl twice and the keymap rejects the root.
  if (IS_MAC) return "ctrl+cmd+s";
  return "mod+alt+s";
}

function tabLabel(tab: TabSpec): string {
  return tr(tab.labelKey, tab.fallback);
}

export function openPalette(): void {
  paletteOpen.set(true);
}

export function openCommandBar(): void {
  if (IS_MAC) {
    commandBarRequests.update((n) => n + 1);
    return;
  }
  paletteOpen.update((open) => !open);
}

async function resumeLastRead(): Promise<void> {
  const thread = SyncStore.ready() ? await resumeTarget() : null;
  if (thread !== null) {
    openThread(thread);
    return;
  }
  toast(tr("native_resume_none", "Nothing to resume yet"));
}

async function runUndo(): Promise<void> {
  const entry = await undo();
  if (entry !== null) toast(`${tr("native_undo", "Undo")}: ${entry.label}`);
}

async function runRedo(): Promise<void> {
  const entry = await redo();
  if (entry !== null) toast(`${tr("native_redo", "Redo")}: ${entry.label}`);
}

function runCommand(id: string): void {
  if (id.startsWith("go:")) {
    openRoute(id.slice(3));
    return;
  }
  const actions: Record<string, () => void> = {
    sidebar: toggleSidebar,
    undo: () => void runUndo(),
    redo: () => void runRedo(),
    resume: () => void resumeLastRead(),
    palette: openPalette,
  };
  actions[id]?.();
}

function commandItems(): CommandItem[] {
  const goTo = tr("native_palette_group_go_to", "Go to");
  const act = tr("native_command_group_action", "Actions");
  const items: CommandItem[] = TABS.map((tab) => ({ id: `go:${tab.root}`, label: tabLabel(tab), group: goTo }));
  items.push(
    { id: "resume", label: tr("settings_reading_resume", "Resume reading"), group: act, shortcut: "`" },
    { id: "undo", label: tr("native_undo", "Undo"), group: act, shortcut: "mod+z" },
    { id: "redo", label: tr("native_redo", "Redo"), group: act, shortcut: "mod+shift+z" },
  );
  if (isDesktopLayout()) {
    items.push({ id: "sidebar", label: tr("reader_toggle_sidebar", "Toggle sidebar"), group: act, shortcut: sidebarKey() });
  }
  return items;
}

function commandBarItems(): CommandBarItem[] {
  return commandItems().map((item) => ({
    id: item.id,
    title: item.label,
    group: item.group ?? undefined,
    shortcut: item.shortcut ?? undefined,
  }));
}

function bindHotkeys(): void {
  const bindings: Record<string, () => void> = {
    "mod+k": openCommandBar,
    "/": openPalette,
    "`": () => void resumeLastRead(),
    "mod+z": () => void runUndo(),
    "mod+shift+z": () => void runRedo(),
    "mod+,": () => openRoute("/settings"),
  };
  bindings[sidebarKey()] = toggleSidebar;
  for (const [keystroke, handler] of Object.entries(bindings)) {
    const bare = !keystroke.includes("+");
    try {
      keymap.bind(keystroke, () => handler(), bare ? { when: "notEditing" } : undefined);
    } catch {
      // why: one rejected keystroke must not take the whole root down.
      continue;
    }
  }
}

function bindBack(): void {
  if (!IS_ANDROID) return;
  BackHandler.on("press", () => {
    if (paletteOpen()) {
      paletteOpen.set(false);
      return true;
    }
    if (drawerOpen()) {
      closeDrawer();
      return true;
    }
    if (popRoute()) return true;
    if (activeTab() !== "home" && !isDesktopLayout()) {
      selectTab("home");
      return true;
    }
    return false;
  });
}

function tabItems(): TabBarItem[] {
  return TABS.map((tab) => {
    if (IS_IOS) {
      return { title: tabLabel(tab), icon: Icon({ symbol: tab.symbol }), selectedIcon: Icon({ symbol: tab.selectedSymbol }) };
    }
    const glyphs = TAB_GLYPHS[tab.id];
    return {
      title: tabLabel(tab),
      icon: Icon({ svg: glyphSvg(glyphs.rest) }),
      selectedIcon: Icon({ svg: glyphSvg(glyphs.selected) }),
    };
  });
}

function statusBarStyle(): { foreground: "light" | "dark" } {
  return { foreground: isDark() ? "light" : "dark" };
}

function showsHeader(tab: TabSpec, index: number): boolean {
  return index > 0 || tab.id === "read";
}

function RootInset(props: { inset: boolean; children: JSX.Element }): JSX.Element {
  return (
    <View class="flex-1 bg-background" style={{ paddingTop: props.inset ? safeArea().top : 0 }}>
      {props.children}
    </View>
  );
}

function TabStack(props: { tab: TabSpec }): JSX.Element {
  const visible = (): boolean => activeTab() === props.tab.id;
  return (
    <NavStack
      state={tabStacks[props.tab.id]}
      testID={`tab-stack-${props.tab.id}`}
      class="absolute inset-0"
      style={{ display: visible() ? "flex" : "none" }}
    >
      {(route, index) => (
        <NavPage
          title={showsHeader(props.tab, index()) ? screenTitle(route) : undefined}
          class="bg-background"
          animation={pageTransition()}
          headerClass={ANDROID_HEADER}
          headerLargeTitle={IS_IOS && index() === 0}
          headerTransparent={IS_IOS && index() === 0}
          headerShadowVisible={IS_IOS ? false : undefined}
          statusBar={statusBarStyle()}
          hidesBottomBarWhenPushed={index() > 0}
          headerVisible={showsHeader(props.tab, index())}
        >
          <RootInset inset={!showsHeader(props.tab, index())}>{renderScreen(route)}</RootInset>
        </NavPage>
      )}
    </NavStack>
  );
}

function PhoneShell(): JSX.Element {
  return (
    <View class="flex-1 bg-background">
      <Each of={TABS} key={(tab) => tab.id}>
        {(tab) => <TabStack tab={tab()} />}
      </Each>
      <If when={IS_IOS && !activeTabHidesBar()}>
        <SoftEdges edge="bottom" class="absolute bottom-0 left-0 right-0" />
      </If>
      <TabBar
        class={IS_ANDROID ? "absolute bottom-0 left-0 right-0 bg-background" : "absolute bottom-0 left-0 right-0"}
        items={tabItems()}
        selectedIndex={tabIndex(activeTab())}
        hidden={activeTabHidesBar()}
        onChange={(event) => {
          const tab = TABS[event.index];
          if (tab !== undefined) selectTab(tab.id);
        }}
      />
    </View>
  );
}

function ToolbarButton(props: { symbol: string; label: string; testID?: string; onPress: () => void }): JSX.Element {
  if (IS_MAC) return <KitGlassButton symbol={props.symbol} label={props.label} testID={props.testID} onPress={props.onPress} />;
  return (
    <NativeIconButton
      symbol={props.symbol}
      label={props.label}
      testID={props.testID}
      variant="ghost"
      size="sm"
      onPress={props.onPress}
    />
  );
}

function trafficLightInset(): number {
  if (!IS_MAC || !desktopAvailable) return 12;
  return currentWindow().titleBar().left + 8;
}

function controlsInset(): number {
  if (isDesktopTier() && sidebarOpen()) return 12;
  return trafficLightInset();
}

function sidebarToggleLabel(): string {
  if (sidebarOpen()) return tr("native_hide_sidebar", "Hide sidebar");
  return tr("native_show_sidebar", "Show sidebar");
}

function DesktopToolbar(props: { page: NavPageSlot; route: string }): JSX.Element {
  return (
    <View
      class={IS_MAC ? "flex-row items-center gap-2 pr-3" : "flex-row items-center gap-2 pr-3 bg-background border-b border-border"}
      style={{ height: TITLE_BAR, paddingLeft: controlsInset() }}
      desktop={{ windowDrag: true }}
    >
      <If when={IS_MAC}>
        <KitMaterial material="header" class="absolute inset-0" />
      </If>
      <If when={!(isDesktopTier() && sidebarOpen())}>
        <ToolbarButton symbol="sidebar.left" label={sidebarToggleLabel()} testID="toolbar-sidebar" onPress={toggleSidebar} />
      </If>
      <If when={props.page.pages() > 1}>
        <ToolbarButton symbol="chevron.left" label={tr("native_back", "Back")} onPress={props.page.back} />
      </If>
      <Text class="flex-1 text-base font-semibold text-foreground line-clamp-1">
        {screenTitle(props.route)}
      </Text>
      <ToolbarButton
        symbol="magnifyingglass"
        label={tr("native_menu_command_palette", "Command palette")}
        onPress={openCommandBar}
      />
    </View>
  );
}

function routeInTab(route: string, tab: TabSpec): boolean {
  if (tab.root === "/") return route === "/";
  return route === tab.root || route.startsWith(`${tab.root}/`);
}

function SidebarRow(props: { tab: TabSpec }): JSX.Element {
  return (
    <Toggle
      variant="default"
      size="sm"
      text
      pressed={routeInTab(currentRoute(), props.tab)}
      testID={`nav-row-${props.tab.id}`}
      class="w-full justify-start"
      onPressedChange={() => openRoute(props.tab.root)}
    >
      {tabLabel(props.tab)}
    </Toggle>
  );
}

function sidebarClass(overlay: boolean): string {
  if (overlay) return "absolute top-0 bottom-0 left-0 flex-col bg-sidebar border-r border-sidebar-border shadow-xl";
  if (IS_MAC) return "flex-col";
  return "flex-col bg-sidebar border-r border-sidebar-border";
}

function sidebarHeaderInset(overlay: boolean): number {
  if (overlay) return trafficLightInset();
  return 12;
}

function Sidebar(props: { overlay: boolean }): JSX.Element {
  const topInset = (): number => {
    if (hostIsDesktop) return 0;
    return safeArea().top;
  };
  return (
    <View
      class={sidebarClass(props.overlay)}
      style={{ width: props.overlay ? OVERLAY_SIDEBAR_WIDTH : SIDEBAR_WIDTH, paddingTop: topInset() }}
      testID={props.overlay ? "sidebar-drawer" : "sidebar-pinned"}
    >
      <If when={IS_MAC && !props.overlay}>
        <KitMaterial material="sidebar" class="absolute inset-0" />
      </If>
      <View
        class="flex-row items-center gap-2 pr-3"
        style={{ height: TITLE_BAR, paddingLeft: sidebarHeaderInset(props.overlay) }}
        desktop={{ windowDrag: true }}
      >
        <Text class="flex-1 text-sm font-semibold text-muted-foreground line-clamp-1">EasyQuran</Text>
        <ToolbarButton
          symbol={props.overlay ? "xmark" : "sidebar.left"}
          label={tr("native_hide_sidebar", "Hide sidebar")}
          onPress={toggleSidebar}
        />
      </View>
      <Scroll class="flex-1">
        <View class="gap-1 px-2 pb-4">
          <Each of={TABS} key={(tab) => tab.id}>
            {(tab) => <SidebarRow tab={tab()} />}
          </Each>
        </View>
      </Scroll>
    </View>
  );
}

function useDesktopChrome(): void {
  if (!desktopAvailable) return;
  const window = currentWindow();
  effect(() => {
    window.set({ titleBar: { style: "hidden", height: TITLE_BAR } });
    if (IS_MAC) window.set({ transparent: true, backdrop: "none" });
    return () => {
      window.set({ titleBar: { style: "default", height: null } });
      if (IS_MAC) window.set({ transparent: false });
    };
  });
}

function SidebarHeaderButton(): JSX.Element {
  return (
    <NativeIconButton
      symbol="sidebar.left"
      label={sidebarToggleLabel()}
      testID="header-sidebar"
      onPress={toggleSidebar}
    />
  );
}

function ReadingPane(props: { children: JSX.Element }): JSX.Element {
  return (
    <View class="flex-1 w-full self-center" style={{ maxWidth: isTabletTier() ? READING_MAX : undefined }}>
      {props.children}
    </View>
  );
}

function MainStack(): JSX.Element {
  return (
    <NavStack state={desktopStack} class="flex-1" testID="desktop-stack">
      {(route, index) => (
        <NavPage
          title={screenTitle(route)}
          animation={pageTransition()}
          headerClass={ANDROID_HEADER}
          headerShadowVisible={IS_IOS ? false : undefined}
          statusBar={statusBarStyle()}
          headerLeft={index() === 0 ? <SidebarHeaderButton /> : undefined}
          header={(page) => <DesktopToolbar page={page} route={route} />}
        >
          <ReadingPane>{renderScreen(route)}</ReadingPane>
        </NavPage>
      )}
    </NavStack>
  );
}

function Drawer(): JSX.Element {
  return (
    <If when={drawerOpen()}>
      <Pressable
        class="absolute inset-0 bg-black/30"
        accessibilityLabel={tr("native_hide_sidebar", "Hide sidebar")}
        testID="sidebar-scrim"
        onPress={closeDrawer}
      />
      <Sidebar overlay />
    </If>
  );
}

function WideShell(): JSX.Element {
  useDesktopChrome();
  return (
    <View class={IS_MAC ? "flex-1 flex-row" : "flex-1 flex-row bg-background"}>
      <If when={isDesktopTier() && sidebarOpen()}>
        <Sidebar overlay={false} />
      </If>
      <View class="flex-1 bg-background">
        <MainStack />
      </View>
      <Drawer />
    </View>
  );
}

function Palette(): JSX.Element {
  return (
    <Dialog
      open={paletteOpen()}
      animation="fade"
      accessibilityLabel={tr("native_menu_command_palette", "Command palette")}
      backdropClass="bg-black/30"
      class="self-center mt-24 w-[560px] max-w-[90%]"
      onOpenChange={(event) => paletteOpen.set(event.open)}
    >
      <Command
        items={commandItems()}
        autoFocus
        placeholder={tr("native_palette_placeholder", "Type a command or search")}
        onSelect={(id) => {
          paletteOpen.set(false);
          runCommand(id);
        }}
      />
    </Dialog>
  );
}

export function Shell(): JSX.Element {
  void bootstrap();
  bindHotkeys();
  bindBack();
  onDeepLink(openRoute);
  effect(() => reportRoute(currentRoute()));
  effect(() => noteRoute(currentRoute()));
  return (
    <View class={IS_MAC && isDesktopLayout() ? "flex-1" : "flex-1 bg-background"}>
      <If when={isDesktopLayout()} else={<PhoneShell />}>
        <WideShell />
      </If>
      <Palette />
      <If when={IS_MAC}>
        <CommandBar
          class="absolute"
          style={{ width: 0, height: 0 }}
          items={commandBarItems()}
          openCount={commandBarRequests()}
          copy={{
            placeholder: tr("native_command_bar_placeholder", "Search commands"),
            empty: tr("native_command_bar_empty", "No results"),
            open: tr("native_command_bar_open", "Open"),
            show: tr("native_command_bar_show", "Show EasyQuran"),
            quit: tr("native_command_bar_quit", "Quit"),
          }}
          onRun={(event) => runCommand(event.value)}
        />
      </If>
      <AudioDock />
      <Toaster />
    </View>
  );
}
