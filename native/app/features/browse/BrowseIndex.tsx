import type { JSX } from "nsh";
import { computed, List, signal, Text, View } from "nsh";
import { EqRoutes, type DivisionKind } from "eq-native";
import { Pressable } from "shadcn-nsh/pressable";

import { activeTabHidesBar, isDesktopLayout } from "../../shell/router";
import { tr } from "../../stores/app";
import { PlatformSegmented, tabBarBottomInset } from "../../ui";
import { trArgs } from "./copy";
import { divisionList, openPath, surahList, verseLabel } from "./data";

export type BrowseTab = "surah" | "juz" | "page" | "hizb";

export const BROWSE_TABS: readonly BrowseTab[] = ["surah", "juz", "page", "hizb"];

const ROW_HEIGHT = 64;

interface IndexRow {
  key: string;
  number: number;
  title: string;
  detail: string;
  trailing: string;
  path: string | null;
}

interface TabCopy {
  labelKey: string;
  label: string;
  countKey: string;
  count: string;
  itemKey: string;
  item: string;
}

const TAB_COPY: Record<BrowseTab, TabCopy> = {
  surah: {
    labelKey: "reader_index_surahs_title",
    label: "Surahs",
    countKey: "native_index_surah_count",
    count: "{count} surahs",
    itemKey: "",
    item: "",
  },
  juz: {
    labelKey: "reader_index_juz_title",
    label: "Juz",
    countKey: "reader_juz_count",
    count: "{count} ajzāʼ",
    itemKey: "reader_juz_item",
    item: "Juz {index}",
  },
  page: {
    labelKey: "reader_index_pages_title",
    label: "Pages",
    countKey: "native_index_page_count",
    count: "{count} pages",
    itemKey: "reader_page_item",
    item: "Page {index}",
  },
  hizb: {
    labelKey: "native_index_hizb_title",
    label: "Hizb",
    countKey: "native_index_hizb_count",
    count: "{count} ahzab",
    itemKey: "reader_hizb_item",
    item: "Hizb {index}",
  },
};

const DIVISION_KIND: Record<Exclude<BrowseTab, "surah">, DivisionKind> = {
  juz: "juz",
  page: "page",
  hizb: "hizb",
};

const DIVISION_PATH: Record<Exclude<BrowseTab, "surah">, (n: number) => string | null> = {
  juz: (n) => EqRoutes.juzPath(n),
  page: (n) => EqRoutes.pagePath(n),
  hizb: (n) => EqRoutes.hizbPath(n),
};

export function browseTabLabel(tab: BrowseTab): string {
  const copy = TAB_COPY[tab];
  return tr(copy.labelKey, copy.label);
}

function surahRows(): IndexRow[] {
  return surahList().map((surah) => ({
    key: `surah:${surah.num}`,
    number: surah.num,
    title: surah.name,
    detail: `${surah.meaning} · ${trArgs("reader_index_ayah_count", "{count} ayahs", { count: surah.ayahCount })}`,
    trailing: surah.arabic,
    path: EqRoutes.surahPath(surah.num),
  }));
}

function divisionRows(tab: Exclude<BrowseTab, "surah">): IndexRow[] {
  const copy = TAB_COPY[tab];
  return divisionList(DIVISION_KIND[tab]).map((division) => ({
    key: `${tab}:${division.index}`,
    number: division.index,
    title: trArgs(copy.itemKey, copy.item, { index: division.index }),
    detail: verseLabel(division.first.surah, division.first.ayah),
    trailing: "",
    path: DIVISION_PATH[tab](division.index),
  }));
}

function rowsFor(tab: BrowseTab): IndexRow[] {
  if (tab === "surah") return surahRows();
  return divisionRows(tab);
}

function IndexRowView(props: { row: () => IndexRow }): JSX.Element {
  return (
    <Pressable
      class="flex-row items-center gap-3 border-b border-border"
      style={{ height: ROW_HEIGHT }}
      accessibilityLabel={props.row().title}
      testID={`browse-row-${props.row().key}`}
      onPress={() => openPath(props.row().path)}
    >
      <View class="flex-1 flex-row items-center gap-3">
        <View class="h-9 w-9 items-center justify-center rounded-full border border-border bg-muted">
          <Text class="text-xs font-semibold text-foreground">{String(props.row().number)}</Text>
        </View>
        <View class="flex-1 gap-0.5">
          <Text class="text-base font-medium text-foreground line-clamp-1">
            {props.row().title}
          </Text>
          <Text class="text-xs text-muted-foreground line-clamp-1">
            {props.row().detail}
          </Text>
        </View>
        <Text
          class="text-xl text-foreground line-clamp-1"
          style={{ fontFamily: "kfgqpc_hafs_uthmanic_script", writingDirection: "rtl" }}
        >
          {props.row().trailing}
        </Text>
      </View>
    </Pressable>
  );
}

export interface BrowseIndexProps {
  initial?: BrowseTab;
}

export function BrowseIndex(props: BrowseIndexProps): JSX.Element {
  const tab = signal<BrowseTab>(props.initial ?? "surah");
  const rows = computed(() => rowsFor(tab()));
  const caption = computed(() => {
    const copy = TAB_COPY[tab()];
    return trArgs(copy.countKey, copy.count, { count: rows().length });
  });
  return (
    <View class="flex-1 bg-background">
      <View class="px-4 pb-2 pt-3">
        <PlatformSegmented
          class="w-full"
          items={BROWSE_TABS.map(browseTabLabel)}
          selected={BROWSE_TABS.indexOf(tab())}
          label={tr("reader_browse", "Browse")}
          testID="browse-segments"
          onChange={(index) => {
            const next = BROWSE_TABS[index];
            if (next !== undefined) tab.set(next);
          }}
        />
      </View>
      <List
        each={rows()}
        keyExtractor={(row) => row.key}
        class="flex-1"
        contentClass="px-4"
        footer={<View style={{ height: tabBarBottomInset(activeTabHidesBar(), isDesktopLayout()) }} />}
        testID="browse-list"
        header={
          <Text class="pb-1 pt-2 text-xs font-semibold uppercase tracking-wide text-muted-foreground" testID="browse-count">
            {caption()}
          </Text>
        }
      >
        {(row) => <IndexRowView row={row} />}
      </List>
    </View>
  );
}
