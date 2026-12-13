import type { JSX } from "nsh";
import { computed, effect, Keyboard, List, signal, Text, View } from "nsh";
import { EqRoutes } from "eq-native";
import type { IconNode } from "shadcn-nsh";
import { Pressable } from "shadcn-nsh/pressable";

import { activeTabHidesBar, isDesktopLayout } from "../../shell/router";
import { QuranStore, tr } from "../../stores/app";
import { NativeActionMenu, NativeIconButton, PlatformButton, PlatformSearchField, tabBarBottomInset } from "../../ui";
import { trArgs } from "../browse/copy";
import { ayahPath, openPath, verseLabel, type SurahInfo } from "../browse/data";
import {
  createSearchEngine,
  isArabicQuery,
  QURAN_SECTION,
  sourceName,
  surahSuggestions,
  translationSources,
  type SearchEngine,
  type SearchHit,
  type SearchSection,
  type SearchSource,
} from "./engine";
import { highlightPieces } from "./highlight";
import { createVoiceSearch } from "./voice";

const DEBOUNCE_MS = 250;

const MIC_ICON: IconNode = [
  ["path", { d: "M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z" }],
  ["path", { d: "M19 10v2a7 7 0 0 1-14 0v-2" }],
  ["path", { d: "M12 19v3" }],
];

const QUICK_QUERIES: readonly string[] = ["Al-Fatihah", "Al-Kahf", "Ya-Sin", "Ar-Rahman", "Al-Mulk", "2:255"];

type SearchRow =
  | { type: "idle"; key: string }
  | { type: "note"; key: string; text: string }
  | { type: "caption"; key: string; text: string }
  | { type: "surah"; key: string; surah: SurahInfo }
  | { type: "heading"; key: string; title: string; count: string }
  | { type: "hit"; key: string; source: string; hit: SearchHit }
  | { type: "more"; key: string; source: string; loading: boolean }
  | { type: "retry"; key: string; source: string };

interface RowContext {
  engine: SearchEngine;
  sources: () => readonly SearchSource[];
  pickQuery: (text: string) => void;
}

function sectionTitle(id: string, sources: readonly SearchSource[]): string {
  if (id === QURAN_SECTION) return tr("search_section_quran", "Arabic");
  return sourceName(sources, id);
}

function sectionRows(section: SearchSection, sources: readonly SearchSource[]): SearchRow[] {
  const rows: SearchRow[] = [
    {
      type: "heading",
      key: `heading:${section.id}`,
      title: sectionTitle(section.id, sources),
      count: trArgs("search_count", "{count} results", { count: section.total }),
    },
  ];
  if (section.failed) {
    rows.push({ type: "retry", key: `retry:${section.id}`, source: section.id });
    return rows;
  }
  for (const hit of section.hits) rows.push({ type: "hit", key: `hit:${section.id}:${hit.key}`, source: section.id, hit });
  if (!section.loading && section.hits.length === 0) {
    rows.push({ type: "note", key: `none:${section.id}`, text: tr("search_no_results", "No results.") });
  }
  if (section.loading || section.hits.length < section.total) {
    rows.push({ type: "more", key: `more:${section.id}`, source: section.id, loading: section.loading });
  }
  return rows;
}

function SurahRow(props: { surah: SurahInfo }): JSX.Element {
  return (
    <Pressable
      class="flex-row items-center gap-3 rounded-lg px-3 py-2"
      accessibilityLabel={props.surah.name}
      onPress={() => openPath(EqRoutes.surahPath(props.surah.num))}
    >
      <View class="flex-1 flex-row items-center gap-3">
        <Text class="w-8 text-sm text-muted-foreground">{String(props.surah.num)}</Text>
        <View class="flex-1">
          <Text class="text-sm font-medium text-foreground line-clamp-1">{props.surah.name}</Text>
          <Text class="text-xs text-muted-foreground line-clamp-1">{props.surah.meaning}</Text>
        </View>
        <Text class="text-lg text-foreground" style={{ writingDirection: "rtl" }}>
          {props.surah.arabic}
        </Text>
      </View>
    </Pressable>
  );
}

function hitPath(source: string, hit: SearchHit): string | null {
  if (source === QURAN_SECTION) return ayahPath(hit.surah, hit.ayah);
  return ayahPath(hit.surah, hit.ayah, source);
}

function HitRow(props: { source: string; hit: SearchHit }): JSX.Element {
  const rtl = props.source === QURAN_SECTION;
  return (
    <Pressable
      class="gap-1 rounded-lg border border-border bg-card p-3"
      accessibilityLabel={verseLabel(props.hit.surah, props.hit.ayah)}
      onPress={() => openPath(hitPath(props.source, props.hit))}
    >
      <View class="gap-1">
        <Text class="text-xs font-medium text-muted-foreground">{verseLabel(props.hit.surah, props.hit.ayah)}</Text>
        <Text
          class={rtl ? "text-xl leading-loose text-foreground" : "text-sm text-foreground"}
          style={{ writingDirection: rtl ? "rtl" : "ltr" }}
        >
          <Each of={highlightPieces(props.hit.text, props.hit.highlights)}>
            {(piece) => <Text class={piece().lit ? "font-semibold text-primary" : ""}>{piece().text}</Text>}
          </Each>
        </Text>
      </View>
    </Pressable>
  );
}

function renderRow(row: SearchRow, context: RowContext): JSX.Element {
  switch (row.type) {
    case "idle":
      return (
        <View class="gap-4 pt-2">
          <Text class="text-sm text-muted-foreground">
            {tr("native_search_idle", "Search the Quran and the translations you pick.")}
          </Text>
          <View class="gap-2">
            <Text class="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
              {tr("search_section_surahs", "Surahs")}
            </Text>
            <View class="flex-row flex-wrap gap-2">
              <Each of={QUICK_QUERIES}>
                {(item) => (
                  <Pressable
                    class="h-9 justify-center rounded-full border border-border bg-card px-4"
                    accessibilityLabel={item()}
                    onPress={() => context.pickQuery(item())}
                  >
                    <Text class="text-sm font-medium text-foreground">{item()}</Text>
                  </Pressable>
                )}
              </Each>
            </View>
          </View>
        </View>
      );
    case "note":
      return <Text class="py-2 text-sm text-muted-foreground">{row.text}</Text>;
    case "caption":
      return <Text class="pt-3 text-xs font-medium uppercase text-muted-foreground">{row.text}</Text>;
    case "surah":
      return <SurahRow surah={row.surah} />;
    case "heading":
      return (
        <View class="flex-row items-baseline justify-between pt-4">
          <Text class="text-xs font-medium uppercase text-muted-foreground">{row.title}</Text>
          <Text class="text-xs text-muted-foreground">{row.count}</Text>
        </View>
      );
    case "hit":
      return <HitRow source={row.source} hit={row.hit} />;
    case "more":
      return (
        <PlatformButton
          variant="plain"
          title={row.loading ? tr("search_loading_more", "Loading more…") : tr("search_load_more", "Show more")}
          disabled={row.loading}
          onPress={() => context.engine.loadMore(row.source)}
        />
      );
    case "retry":
      return (
        <View class="gap-2 py-2">
          <Text class="text-sm text-destructive">{tr("search_error_section", "This translation could not be searched.")}</Text>
          <PlatformButton variant="tinted" title={tr("search_retry", "Retry")} onPress={() => context.engine.retry(row.source)} />
        </View>
      );
  }
}

function defaultPicks(sources: readonly SearchSource[]): string[] {
  const bundled = QuranStore.bundled();
  if (sources.some((source) => source.id === bundled)) return [bundled];
  return sources.slice(0, 1).map((source) => source.id);
}

export function SearchScreen(): JSX.Element {
  const engine = createSearchEngine();
  const query = signal("");
  const picked = signal<string[] | null>(null);
  const voice = createVoiceSearch((text) => query.set(text));
  const sources = computed(() => translationSources(QuranStore.installed()));
  const selected = computed(() => picked() ?? defaultPicks(sources()));

  if (QuranStore.installed().length === 0) void QuranStore.reloadInstalled();

  effect(() => {
    const text = query();
    const ids = selected();
    const timer = setTimeout(() => engine.run(text, ids), DEBOUNCE_MS);
    return () => clearTimeout(timer);
  });

  function togglePick(index: number): void {
    const source = sources()[index];
    if (source === undefined) return;
    const current = selected();
    if (current.includes(source.id)) {
      picked.set(current.filter((id) => id !== source.id));
      return;
    }
    picked.set([...current, source.id]);
  }

  const rows = computed<SearchRow[]>(() => {
    const text = engine.activeQuery();
    const phase = engine.phase();
    if (phase === "idle") {
      return [{ type: "idle", key: "idle" }];
    }
    const out: SearchRow[] = [];
    const surahs = surahSuggestions(text);
    if (surahs.length > 0) {
      out.push({ type: "caption", key: "surahs", text: tr("search_section_surahs", "Surahs") });
      for (const surah of surahs) out.push({ type: "surah", key: `surah:${surah.num}`, surah });
    }
    if (phase === "tooShort") {
      out.push({ type: "note", key: "short", text: tr("search_too_short", "Keep typing — at least 3 characters.") });
      return out;
    }
    if (isArabicQuery(text)) {
      out.push({ type: "note", key: "arabic", text: tr("search_arabic_only_note", "Arabic query — showing Arabic text and surahs only.") });
    }
    for (const section of engine.sections()) out.push(...sectionRows(section, sources()));
    return out;
  });

  const context: RowContext = { engine, sources, pickQuery: (text) => query.set(text) };

  return (
    <View class="flex-1 bg-background">
      <View class="flex-row items-center gap-2 px-4 pb-2 pt-3">
        <View class="flex-1">
          <PlatformSearchField
            text={query()}
            placeholder={tr("search_placeholder", "Search the Quran and translations…")}
            label={tr("search_input_label", "Search query")}
            testID="search-field"
            onChange={(text) => query.set(text)}
          />
        </View>
        <If when={voice.available()}>
          <NativeIconButton
            symbol={voice.listening() ? "stop.circle" : "mic"}
            icon={MIC_ICON}
            label={voice.listening() ? tr("search_voice_stop", "Stop listening") : tr("search_voice_start", "Search by voice")}
            testID="search-voice"
            onPress={() => voice.toggle()}
          />
        </If>
        <If when={sources().length > 0}>
          <NativeActionMenu
            symbol="line.3.horizontal.decrease.circle"
            label={tr("search_filter_open", "Translations")}
            title={tr("search_filter_title", "Pick translations")}
            items={sources().map((source) => ({ title: source.name, checked: selected().includes(source.id) }))}
            testID="search-translations"
            onSelect={(choice) => togglePick(choice.index)}
          />
        </If>
      </View>
      <List
        each={rows()}
        keyExtractor={(row) => row.key}
        class="flex-1"
        contentClass="gap-2 px-4"
        footer={<View style={{ height: tabBarBottomInset(activeTabHidesBar(), isDesktopLayout()) }} />}
        keyboardDismissMode="interactive"
        accessibilityLabel={tr("search_results_label", "Search results")}
        testID="search-results"
        onTouchEnd={() => Keyboard.dismiss()}
      >
        {(row) => <View>{renderRow(row(), context)}</View>}
      </List>
    </View>
  );
}
