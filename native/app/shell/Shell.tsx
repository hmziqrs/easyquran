import type { JSX } from "nsh";
import { effect, keymap, platform, signal, Scroll, Text, View } from "nsh";
import { Dialog } from "nsh/base";
import { currentWindow, isAvailable as desktopAvailable } from "nsh/desktop";
import { BackHandler, Icon, TabBar, type TabBarItem } from "nsh/mobile";
import { CommandBar, type CommandBarItem, KitGlassButton, KitMaterial, SoftEdges } from "eq-native";
import { Button } from "shadcn-nsh/button";
import { Command, type CommandItem } from "shadcn-nsh/command";
import { NavPage, NavStack, type NavPageSlot } from "shadcn-nsh/nav-stack";
import { toast, Toaster } from "shadcn-nsh/toast";

import { bootstrap, getSync, onDeepLink, reportRoute, tr } from "../stores/app";
import { isDark } from "../theme";
import { AudioDock } from "../features/audio";
import { redo, undo } from "../stores/undo";
import {
  activeTab,
  activeTabHidesBar,
  currentRoute,
  desktopStack,
  isDesktopLayout,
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
const IS_MAC = platform.os === "macos";
const IS_IOS = platform.os === "ios";
const IS_ANDROID = platform.os === "android";

const paletteOpen = signal(false);
const commandBarRequests = signal(0);

const TAB_SVGS: Record<TabSpec["id"], string> = {
  home: svg('<path d="M3 10.5 12 3l9 7.5"/><path d="M5 9.5V21h14V9.5"/>'),
  read: svg('<path d="M2 4h7a3 3 0 0 1 3 3v14a2 2 0 0 0-2-2H2z"/><path d="M22 4h-7a3 3 0 0 0-3 3v14a2 2 0 0 1 2-2h8z"/>'),
  bookmarks: svg('<path d="M19 21l-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z"/>'),
  search: svg('<circle cx="11" cy="11" r="7"/><path d="m21 21-4.3-4.3"/>'),
  settings: svg('<circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M4.2 4.2l2.1 2.1M17.7 17.7l2.1 2.1M2 12h3M19 12h3M4.2 19.8l2.1-2.1M17.7 6.3l2.1-2.1"/>'),
};

function svg(body: string): string {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${body}</svg>`;
}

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
  const sync = getSync();
  const offer = sync.ready ? await sync.resumeOffer() : null;
  if (offer !== null && offer.startsWith("/")) {
    openRoute(offer);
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
    return { title: tabLabel(tab), icon: Icon({ svg: TAB_SVGS[tab.id] }) };
  });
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
          title={screenTitle(route)}
          class="bg-background"
          headerClass={IS_ANDROID ? "bg-background text-foreground tint-foreground" : undefined}
          headerLargeTitle={IS_IOS && index() === 0}
          headerTransparent={IS_IOS && index() === 0}
          headerShadowVisible={IS_IOS ? false : undefined}
          statusBar={{ foreground: isDark() ? "light" : "dark" }}
          hidesBottomBarWhenPushed={index() > 0}
        >
          {renderScreen(route)}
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

function ToolbarButton(props: { symbol: string; label: string; onPress: () => void }): JSX.Element {
  if (IS_MAC) return <KitGlassButton symbol={props.symbol} label={props.label} onPress={props.onPress} />;
  return (
    <Button variant="ghost" size="sm" accessibilityLabel={props.label} onPress={props.onPress}>
      {props.label}
    </Button>
  );
}

function controlsInset(): number {
  if (!IS_MAC || sidebarOpen() || !desktopAvailable) return 12;
  return currentWindow().titleBar().left + 8;
}

function DesktopToolbar(props: { page: NavPageSlot; route: string }): JSX.Element {
  return (
    <View
      class="flex-row items-center gap-2 pr-3"
      style={{ height: TITLE_BAR, paddingLeft: controlsInset() }}
      desktop={{ windowDrag: true }}
    >
      <If when={!sidebarOpen()}>
        <ToolbarButton symbol="sidebar.left" label={tr("native_show_sidebar", "Show sidebar")} onPress={toggleSidebar} />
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
    <Button
      variant="ghost"
      size="sm"
      selected={routeInTab(currentRoute(), props.tab)}
      testID={`nav-row-${props.tab.id}`}
      class="w-full justify-start"
      onPress={() => openRoute(props.tab.root)}
    >
      {tabLabel(props.tab)}
    </Button>
  );
}

function Sidebar(): JSX.Element {
  return (
    <View
      class={IS_MAC ? "flex-col" : "flex-col bg-sidebar border-r border-sidebar-border"}
      style={{ width: 240 }}
    >
      <If when={IS_MAC}>
        <KitMaterial material="sidebar" class="absolute inset-0" />
      </If>
      <View
        class="flex-row items-center justify-end px-3"
        style={{ height: TITLE_BAR }}
        desktop={{ windowDrag: true }}
      >
        <ToolbarButton symbol="sidebar.left" label={tr("native_hide_sidebar", "Hide sidebar")} onPress={toggleSidebar} />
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

function DesktopShell(): JSX.Element {
  useDesktopChrome();
  return (
    <View class={IS_MAC ? "flex-1 flex-row" : "flex-1 flex-row bg-background"}>
      <If when={sidebarOpen()}>
        <Sidebar />
      </If>
      <View class="flex-1 bg-background">
        <NavStack state={desktopStack} class="flex-1" testID="desktop-stack">
          {(route) => (
            <NavPage header={(page) => <DesktopToolbar page={page} route={route} />}>{renderScreen(route)}</NavPage>
          )}
        </NavStack>
      </View>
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
  return (
    <View class={IS_MAC && isDesktopLayout() ? "flex-1" : "flex-1 bg-background"}>
      <If when={isDesktopLayout()} else={<PhoneShell />}>
        <DesktopShell />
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
