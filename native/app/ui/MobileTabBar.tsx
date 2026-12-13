import { platform } from "nsh";
import { Icon, TabBar, isAvailable, type TabBarItem, type TabIcon } from "nsh/mobile";
import { SoftEdges } from "eq-native";

import { onIos, type HostProps } from "./platform";

export interface MobileTab {
  id: string;
  title: string;
  symbol: string;
  selectedSymbol?: string;
  androidIcon?: string;
  androidSelectedIcon?: string;
  svg?: string;
  selectedSvg?: string;
  badge?: string | null;
}

export interface MobileTabBarProps extends HostProps {
  tabs: readonly MobileTab[];
  selected: number;
  hidden?: boolean;
  softEdgeHeight?: number;
  onChange?: (index: number, tab: MobileTab) => void;
}

const DEFAULT_SOFT_EDGE_HEIGHT = 96;
const ANDROID_BAR_CLASS = "bg-background";

export const mobileTabBarAvailable = isAvailable;

function tabIcon(symbol: string, svg: string | undefined): TabIcon {
  if (svg) return Icon({ svg, symbol });
  return Icon({ symbol });
}

function restingIcon(tab: MobileTab): TabIcon {
  if (platform.os === "android") return tabIcon(tab.androidIcon ?? tab.symbol, tab.svg);
  return tabIcon(tab.symbol, tab.svg);
}

function selectedIcon(tab: MobileTab): TabIcon | null {
  if (platform.os === "android") {
    if (!tab.androidSelectedIcon && !tab.selectedSvg) return null;
    return tabIcon(tab.androidSelectedIcon ?? tab.androidIcon ?? tab.symbol, tab.selectedSvg);
  }
  if (!tab.selectedSymbol && !tab.selectedSvg) return null;
  return tabIcon(tab.selectedSymbol ?? tab.symbol, tab.selectedSvg);
}

function tabItem(tab: MobileTab): TabBarItem {
  return {
    title: tab.title,
    icon: restingIcon(tab),
    selectedIcon: selectedIcon(tab),
    badge: tab.badge ?? null,
  };
}

function barClass(extra: string | undefined): string | undefined {
  if (platform.os !== "android") return extra;
  if (!extra) return ANDROID_BAR_CLASS;
  return `${ANDROID_BAR_CLASS} ${extra}`;
}

export function MobileTabBar(props: MobileTabBarProps) {
  if (!isAvailable) return null;
  const bar = (
    <TabBar
      items={props.tabs.map(tabItem)}
      selectedIndex={props.selected}
      hidden={props.hidden}
      class={barClass(props.class)}
      style={props.style}
      testID={props.testID}
      onChange={(event) => {
        const tab = props.tabs[event.index];
        if (tab) props.onChange?.(event.index, tab);
      }}
    />
  );
  if (!onIos) return bar;
  return (
    <>
      <If when={!props.hidden}>
        <SoftEdges edge="bottom" height={props.softEdgeHeight ?? DEFAULT_SOFT_EDGE_HEIGHT} />
      </If>
      {bar}
    </>
  );
}
