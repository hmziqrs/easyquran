import type { JSX } from "nsh";
import { computed, effect, Image, List, signal, Text, token, View, windowSize } from "nsh";
import { EqQuran, EqRoutes, EqShare, type EqSync } from "eq-native";
import { Share } from "nsh-share";
import { Pressable } from "shadcn-nsh/pressable";
import { colors } from "shadcn-nsh/theme";
import { toast } from "shadcn-nsh/toast";

import bismillah from "../../../assets/brand/bismillah.svg";
import { activeTabHidesBar, isDesktopLayout, openRoute } from "../../shell/router";
import { getSync, PlatformStore, QuranStore, SyncStore, tr } from "../../stores/app";
import {
  ArabicAyah,
  glyph,
  Icon,
  NativeActionMenu,
  NativeIconButton,
  PlatformButton,
  plainSegments,
  tabBarBottomInset,
  type ActionMenuChoice,
  type ActionMenuItem,
  type GlyphName,
} from "../../ui";
import { trArgs } from "../browse/copy";
import {
  asRecord,
  decodeAyah,
  divisionList,
  numberOf,
  openPath,
  surahInfo,
  surahList,
  surahName,
  verseLabel,
} from "../browse/data";
import { snippetList } from "../azkar/snippets";
import {
  cardKindLabel,
  cardPath,
  cardProgress,
  cardTitle,
  decodeCards,
  decodeWidgets,
  HOME_WIDGET_IDS,
  isHomeWidgetId,
  loadDailyVerse,
  newCardId,
  nextZikrCard,
  readingPlace,
  widgetTitle,
  ZIKR_PRESETS,
  type DailyVerse,
  type HomeCard,
  type HomeWidget,
  type HomeWidgetId,
} from "./model";

const CARD_ROW_HEIGHT = 72;
const WIDE_MIN = 700;
const BISMILLAH_WIDTH = 224;
const BISMILLAH_HEIGHT = Math.round((BISMILLAH_WIDTH * 36) / 176);
const MEANING_WIDTH = 260;
const QURAN_FONT = "kfgqpc_hafs_uthmanic_script";
const SURAH_TITLE_SIZE = 34;
const SURAH_TITLE_LEADING = 64;
const PROGRESS_HEIGHT = 3;
const OFTEN_OPENED: readonly number[] = [1, 18, 36, 55, 67];

type Mutate = (run: (sync: EqSync) => Promise<unknown>) => Promise<void>;

interface IndexLink {
  id: string;
  glyph: GlyphName;
  label: () => string;
  count: () => number;
  path: string;
}

const INDEX_LINKS: readonly IndexLink[] = [
  {
    id: "surah",
    glyph: "book",
    label: () => tr("reader_index_surahs_title", "Surahs"),
    count: () => surahList().length,
    path: "/surah",
  },
  {
    id: "juz",
    glyph: "continuous",
    label: () => tr("reader_index_juz_title", "Juz"),
    count: () => divisionList("juz").length,
    path: "/juz",
  },
  {
    id: "pages",
    glyph: "files",
    label: () => tr("reader_index_pages_title", "Pages"),
    count: () => divisionList("page").length,
    path: "/pages",
  },
  {
    id: "azkar",
    glyph: "sparkle",
    label: () => tr("native_route_azkar", "Azkar"),
    count: () => snippetList().length,
    path: "/azkar",
  },
];

interface LibraryLink {
  id: string;
  glyph: GlyphName;
  key: string;
  fallback: string;
  noteKey: string;
  noteFallback: string;
  path: string;
}

const LIBRARY_LINKS: readonly LibraryLink[] = [
  {
    id: "notes",
    glyph: "note",
    key: "reader_widget_notes_title",
    fallback: "Notes",
    noteKey: "native_home_library_notes_note",
    noteFallback: "Your reflections",
    path: "/bookmarks/notes",
  },
  {
    id: "history",
    glyph: "history",
    key: "reader_threads_history",
    fallback: "History",
    noteKey: "native_home_library_history_note",
    noteFallback: "Where you've been reading",
    path: "/bookmarks/history",
  },
  {
    id: "downloads",
    glyph: "download",
    key: "native_home_library_offline",
    fallback: "Offline packs",
    noteKey: "native_home_library_offline_note",
    noteFallback: "Translations for reading offline",
    path: "/downloads",
  },
];

interface HeroPlace {
  path: string;
  label: string;
  surah: number | null;
  ayah: number | null;
  page: number | null;
  juz: number | null;
}

async function loadHero(sync: EqSync): Promise<HeroPlace | null> {
  const [place, thread] = await Promise.all([readingPlace(), sync.latestThread()]);
  if (place === null) return null;
  const row = asRecord(thread);
  const surah = row === null ? null : numberOf(row, "surah");
  const ayah = row === null ? null : numberOf(row, "ayah");
  if (surah === null || ayah === null) return { ...place, surah: null, ayah: null, page: null, juz: null };
  const position = asRecord(EqQuran.position(surah, ayah));
  return {
    ...place,
    surah,
    ayah,
    page: position === null ? null : numberOf(position, "page"),
    juz: position === null ? null : numberOf(position, "juz"),
  };
}

function visibleSections(widgets: readonly HomeWidget[]): SectionProps["id"][] {
  if (widgets.length === 0) return ["continue-reading", "daily-ayah"];
  const out: SectionProps["id"][] = [];
  for (const widget of widgets) {
    if (widget.visible && isHomeWidgetId(widget.id) && widget.id !== "cards") out.push(widget.id);
  }
  return out;
}

function cardsVisible(widgets: readonly HomeWidget[]): boolean {
  const entry = widgets.find((widget) => widget.id === "cards");
  return entry === undefined || entry.visible;
}

function orderedWidgetIds(widgets: readonly HomeWidget[]): HomeWidgetId[] {
  const known: HomeWidgetId[] = [];
  for (const widget of widgets) {
    if (isHomeWidgetId(widget.id)) known.push(widget.id);
  }
  for (const id of HOME_WIDGET_IDS) {
    if (!known.includes(id)) known.push(id);
  }
  return known;
}

function stepsToNeighbour(widgets: readonly HomeWidget[], id: HomeWidgetId, direction: number): number {
  const at = widgets.findIndex((widget) => widget.id === id);
  if (at < 0) return 0;
  for (let index = at + direction; index >= 0 && index < widgets.length; index += direction) {
    const neighbour = widgets[index];
    if (neighbour !== undefined && isHomeWidgetId(neighbour.id)) return Math.abs(index - at);
  }
  return 0;
}

function Label(props: { title: string; children?: JSX.Element }): JSX.Element {
  return (
    <View class="min-h-9 flex-row items-center justify-between gap-2 ps-1">
      <Text role="header" class="text-sm font-medium text-muted-foreground">
        {props.title}
      </Text>
      {props.children}
    </View>
  );
}

function Opening(): JSX.Element {
  return (
    <View class="items-center gap-3 pt-6">
      <Image
        src={bismillah}
        accessibilityLabel={tr("landing_bismillah", "")}
        style={{ width: BISMILLAH_WIDTH, height: BISMILLAH_HEIGHT, tintColor: token("foreground"), objectFit: "contain" }}
      />
      <Text class="text-center text-sm text-muted-foreground" style={{ maxWidth: MEANING_WIDTH }}>
        {tr("landing_bismillah_meaning", "In the Name of Allah, the Most Gracious, the Most Merciful.")}
      </Text>
    </View>
  );
}

function SearchBar(props: { items: ActionMenuItem[]; onCustomize: (choice: ActionMenuChoice) => void }): JSX.Element {
  return (
    <View class="h-14 flex-row items-center rounded-full border border-border bg-card pe-1">
      <Pressable
        class="h-14 flex-1 flex-row items-center gap-3 rounded-full ps-5"
        accessibilityLabel={tr("landing_search_label", "Search the Qur'an")}
        testID="home-search"
        onPress={() => openRoute("/search")}
      >
        <Icon icon={glyph("search")} size={20} tint={colors.mutedForeground} />
        <Text class="flex-1 text-base text-muted-foreground line-clamp-1">
          {tr("landing_search_placeholder", "Try “Al-Kahf”, “Ya-Sin”, or “2:255”…")}
        </Text>
      </Pressable>
      <NativeActionMenu
        label={tr("native_home_customize", "Customize Home")}
        items={props.items}
        testID="home-customize"
        onSelect={props.onCustomize}
      />
    </View>
  );
}

function OftenOpened(): JSX.Element {
  return (
    <View class="flex-row flex-wrap items-center justify-center gap-2" testID="home-quick-jump">
      <Text class="me-1 text-sm text-muted-foreground">{tr("landing_often_opened", "Often opened")}</Text>
      <Each of={OFTEN_OPENED}>
        {(num) => (
          <Pressable
            class="h-9 justify-center rounded-full border border-border px-3.5"
            accessibilityLabel={surahName(num())}
            testID={`home-link-${(EqRoutes.surahPath(num()) ?? String(num())).replace("/", "")}`}
            onPress={() => openRoute(EqRoutes.surahPath(num()) ?? `/${num()}`)}
          >
            <Text class="text-sm font-medium text-foreground-secondary">{surahName(num())}</Text>
          </Pressable>
        )}
      </Each>
    </View>
  );
}

function ProgressLine(props: { value: number }): JSX.Element {
  const percent = (): number => Math.round(Math.min(1, Math.max(0, props.value)) * 100);
  return (
    <View class="w-full bg-border" style={{ height: PROGRESS_HEIGHT }} accessibilityLabel={`${percent()}%`}>
      <View class="h-full bg-primary" style={{ width: `${percent()}%` }} />
    </View>
  );
}

function heroProgress(place: HeroPlace): number {
  if (place.surah === null || place.ayah === null) return 0;
  const total = surahInfo(place.surah)?.ayahCount ?? 0;
  if (total <= 0) return 0;
  return place.ayah / total;
}

function heroCaption(place: HeroPlace): string {
  const parts: string[] = [];
  if (place.surah !== null && place.ayah !== null) {
    const total = surahInfo(place.surah)?.ayahCount ?? 0;
    parts.push(trArgs("native_home_ayah_of", "Ayah {ayah} of {total}", { ayah: place.ayah, total }));
  }
  if (place.page !== null) parts.push(trArgs("native_home_page_n", "Page {page}", { page: place.page }));
  if (place.juz !== null) parts.push(trArgs("native_home_juz_n", "Juz {juz}", { juz: place.juz }));
  return parts.join(" · ");
}

function surahCaption(num: number): string {
  const info = surahInfo(num);
  if (info === undefined) return "";
  const ayahs = trArgs("landing_surah_ayahs", "{count} ayahs", { count: info.ayahCount });
  return `${info.meaning} · ${ayahs}`;
}

interface ReadingPanelProps {
  eyebrow: string;
  arabic: string;
  title: string;
  detail: string;
  progress: number | null;
  path: string;
  testID: string;
}

function ReadingPanel(props: ReadingPanelProps): JSX.Element {
  return (
    <Pressable
      class="overflow-hidden rounded-xl border border-border bg-card"
      accessibilityLabel={`${props.eyebrow}: ${props.title}`}
      testID={props.testID}
      onPress={() => openRoute(props.path)}
    >
      <View class="flex-row items-center justify-between gap-3 px-5 pt-4">
        <Text class="flex-1 text-sm font-medium text-muted-foreground line-clamp-1">{props.eyebrow}</Text>
        <Icon icon={glyph("book")} size={18} tint={colors.mutedForeground} />
      </View>
      <If when={props.arabic}>
        {(arabic) => (
          <Text
            class="px-5 pt-3 pb-4 text-center text-foreground"
            style={{ fontFamily: QURAN_FONT, writingDirection: "rtl", fontSize: SURAH_TITLE_SIZE, lineHeight: SURAH_TITLE_LEADING }}
          >
            {arabic()}
          </Text>
        )}
      </If>
      <View class="mx-5 border-t border-border" />
      <View class="flex-row items-center gap-4 px-5 pt-4 pb-5">
        <View class="flex-1 gap-1">
          <Text class="text-lg font-semibold text-foreground line-clamp-1">{props.title}</Text>
          <If when={props.detail}>
            <Text class="text-sm text-muted-foreground line-clamp-1">{props.detail}</Text>
          </If>
        </View>
        <View class="size-11 items-center justify-center rounded-full bg-primary">
          <Icon icon={glyph("arrow-right")} size={20} tint={colors.primaryForeground} />
        </View>
      </View>
      <If when={props.progress !== null}>
        <ProgressLine value={props.progress ?? 0} />
      </If>
    </Pressable>
  );
}

function placeSurah(place: HeroPlace): number | null {
  return place.surah;
}

function ContinueReading(props: { place: HeroPlace | null }): JSX.Element {
  const start = 1;
  return (
    <If
      when={props.place}
      else={
        <ReadingPanel
          eyebrow={tr("native_home_start_eyebrow", "Begin reading")}
          arabic={surahInfo(start)?.arabic ?? ""}
          title={surahName(start)}
          detail={surahCaption(start)}
          progress={null}
          path={EqRoutes.surahPath(start) ?? `/${start}`}
          testID="home-start"
        />
      }
    >
      {(place) => (
        <If
          when={placeSurah(place())}
          else={
            <ReadingPanel
              eyebrow={widgetTitle("continue-reading")}
              arabic=""
              title={place().label}
              detail=""
              progress={null}
              path={place().path}
              testID="home-continue"
            />
          }
        >
          {(surah) => (
            <ReadingPanel
              eyebrow={widgetTitle("continue-reading")}
              arabic={surahInfo(surah())?.arabic ?? ""}
              title={surahName(surah())}
              detail={heroCaption(place())}
              progress={heroProgress(place())}
              path={place().path}
              testID="home-continue"
            />
          )}
        </If>
      )}
    </If>
  );
}

const share = new Share();

async function shareVerse(verse: DailyVerse, meaning: string | null): Promise<void> {
  const link = EqShare.verseLink(verse.surah, verse.ayah, null);
  const body = [verse.text ?? "", meaning ?? ""].filter((part) => part !== "").join("\n\n");
  try {
    await share.share({ title: EqShare.verseRef(verse.surah, verse.ayah), text: EqShare.verseShareText(body, verse.surah, verse.ayah, link) });
  } catch (error) {
    PlatformStore.breadcrumb(`daily ayah share failed: ${String(error)}`);
  }
}

function DailyAyahPanel(props: { verse: DailyVerse | null; meaning: string | null; failed: boolean }): JSX.Element {
  return (
    <View class="gap-4 rounded-xl border border-border bg-card px-5 pt-4 pb-2" testID="home-daily-ayah">
      <Text role="header" class="text-sm font-medium text-muted-foreground">
        {widgetTitle("daily-ayah")}
      </Text>
      <If when={props.failed}>
        <Text class="pb-3 text-sm text-muted-foreground">
          {tr("reader_widget_daily_ayah_unavailable", "Couldn't load today's ayah. Check your connection.")}
        </Text>
      </If>
      <If when={props.verse}>
        {(verse) => (
          <View class="gap-4">
            <If when={verse().text}>
              {(text) => <ArabicAyah segments={plainSegments(text())} number={verse().ayah} size={26} />}
            </If>
            <If when={props.meaning}>
              {(meaning) => <Text class="text-base leading-relaxed text-foreground-secondary">{meaning()}</Text>}
            </If>
            <View class="flex-row items-center gap-1 border-t border-border pt-1">
              <Text class="flex-1 text-sm text-muted-foreground line-clamp-1">{verseLabel(verse().surah, verse().ayah)}</Text>
              <NativeIconButton
                symbol="square.and.arrow.up"
                label={tr("reader_share", "Share")}
                testID="home-daily-share"
                onPress={() => void shareVerse(verse(), props.meaning)}
              />
              <PlatformButton
                variant="plain"
                title={tr("reader_widget_daily_ayah_open", "Open")}
                testID="home-daily-open"
                onPress={() => openRoute("/daily-ayah")}
              />
            </View>
          </View>
        )}
      </If>
    </View>
  );
}

function IndexCell(props: { link: IndexLink; first: boolean }): JSX.Element {
  return (
    <Pressable
      class={props.first ? "flex-1 items-center gap-1.5 py-4" : "flex-1 items-center gap-1.5 border-s border-border py-4"}
      accessibilityLabel={`${props.link.count()} ${props.link.label()}`}
      testID={`home-link-${props.link.id}`}
      onPress={() => openRoute(props.link.path)}
    >
      <Icon icon={glyph(props.link.glyph)} size={20} tint={colors.mutedForeground} />
      <Text class="text-xl font-semibold text-foreground">{String(props.link.count())}</Text>
      <Text class="text-xs text-muted-foreground line-clamp-1">{props.link.label()}</Text>
    </Pressable>
  );
}

function Browse(): JSX.Element {
  return (
    <View class="gap-2" testID="home-browse">
      <Label title={tr("landing_index_label", "Browse the Qur'an")} />
      <View class="flex-row overflow-hidden rounded-xl border border-border bg-card">
        <Each of={INDEX_LINKS} key={(link) => link.id}>
          {(link, index) => <IndexCell link={link()} first={index() === 0} />}
        </Each>
      </View>
    </View>
  );
}

function LibraryRow(props: { link: LibraryLink; last: boolean }): JSX.Element {
  return (
    <Pressable
      accessibilityLabel={tr(props.link.key, props.link.fallback)}
      testID={`home-library-${props.link.id}`}
      onPress={() => openRoute(props.link.path)}
    >
      <View class="min-h-16 flex-row items-center gap-4 ps-5 pe-4">
        <Icon icon={glyph(props.link.glyph)} size={20} tint={colors.mutedForeground} />
        <View class={props.last ? "min-h-16 flex-1 flex-row items-center gap-3" : "min-h-16 flex-1 flex-row items-center gap-3 border-b border-border"}>
          <View class="flex-1 gap-0.5 py-3">
            <Text class="text-base font-medium text-foreground">{tr(props.link.key, props.link.fallback)}</Text>
            <Text class="text-sm text-muted-foreground line-clamp-1">{tr(props.link.noteKey, props.link.noteFallback)}</Text>
          </View>
          <Icon icon={glyph("caret-right")} size={16} tint={colors.mutedForeground} />
        </View>
      </View>
    </Pressable>
  );
}

function Library(): JSX.Element {
  return (
    <View class="gap-2" testID="home-library">
      <Label title={tr("native_home_library", "Library")} />
      <View class="overflow-hidden rounded-xl border border-border bg-card">
        <Each of={LIBRARY_LINKS} key={(link) => link.id}>
          {(link, index) => <LibraryRow link={link()} last={index() === LIBRARY_LINKS.length - 1} />}
        </Each>
      </View>
    </View>
  );
}

interface SectionProps {
  id: Exclude<HomeWidgetId, "cards">;
  place: HeroPlace | null;
  verse: DailyVerse | null;
  meaning: string | null;
  failed: boolean;
}

const SECTION_VIEWS: Record<SectionProps["id"], (props: SectionProps) => JSX.Element> = {
  "continue-reading": (props) => <ContinueReading place={props.place} />,
  "daily-ayah": (props) => <DailyAyahPanel verse={props.verse} meaning={props.meaning} failed={props.failed} />,
};

function HomeSection(props: SectionProps): JSX.Element {
  return SECTION_VIEWS[props.id](props);
}

function SectionColumn(props: {
  ids: readonly SectionProps["id"][];
  data: Omit<SectionProps, "id">;
  browse: boolean;
  library: boolean;
}): JSX.Element {
  return (
    <View class="flex-1 gap-7">
      <Each of={props.ids}>
        {(id) => (
          <HomeSection id={id()} place={props.data.place} verse={props.data.verse} meaning={props.data.meaning} failed={props.data.failed} />
        )}
      </Each>
      <If when={props.browse}>
        <Browse />
      </If>
      <If when={props.library}>
        <Library />
      </If>
    </View>
  );
}

function addCardItems(): ActionMenuItem[] {
  return [
    { title: cardKindLabel("zikr"), children: ZIKR_PRESETS.map((title) => ({ title })) },
    { title: cardKindLabel("snippet"), children: snippetList().map((snippet) => ({ title: snippet.title })) },
  ];
}

function cardFromChoice(choice: ActionMenuChoice): Record<string, unknown> | null {
  if (choice.child === null) return null;
  if (choice.index === 0) {
    const text = ZIKR_PRESETS[choice.child];
    if (text === undefined) return null;
    return { id: newCardId(), kind: "zikr", text };
  }
  const snippet = snippetList()[choice.child];
  if (snippet === undefined) return null;
  return { id: newCardId(), kind: "snippet", slug: snippet.slug, sourceId: null };
}

function CardsHeader(props: { cards: readonly HomeCard[]; mutate: Mutate }): JSX.Element {
  const next = computed(() => nextZikrCard(props.cards, "", ""));
  const nextPath = computed(() => {
    const card = next();
    if (card === null) return null;
    return cardPath(card);
  });
  const nextLabel = computed(() => {
    const card = next();
    if (card === null) return tr("reader_zikr_all_done", "You've finished every card on your list.");
    return trArgs("reader_zikr_next", "Next: {title}", { title: cardTitle(card) });
  });
  return (
    <View class="gap-2">
      <Label title={widgetTitle("cards")}>
        <NativeActionMenu
          symbol="plus"
          label={tr("reader_cards_add", "Add card")}
          title={tr("reader_cards_add_title", "New card")}
          items={addCardItems()}
          testID="home-add-card"
          onSelect={(choice) => {
            const card = cardFromChoice(choice);
            if (card === null) return;
            void props.mutate(async (sync) => {
              const added = await sync.addCard(card);
              toast(added ? tr("reader_cards_added", "Card added.") : tr("reader_cards_full", "Card limit reached — remove one to add another."));
            });
          }}
        />
      </Label>
      <If when={props.cards.length > 0}>
        <Pressable
          class="min-h-12 flex-row items-center gap-3 rounded-xl border border-border px-4 py-3"
          accessibilityLabel={nextLabel()}
          testID="home-next-zikr"
          onPress={() => openPath(nextPath())}
        >
          <Icon icon={glyph("sparkle")} size={18} tint={colors.mutedForeground} />
          <Text class="flex-1 text-sm font-medium text-foreground-secondary line-clamp-1">{nextLabel()}</Text>
        </Pressable>
      </If>
    </View>
  );
}

const CARD_ACTIONS: readonly ((card: HomeCard, mutate: Mutate) => void)[] = [
  (card, mutate) => void mutate((sync) => sync.resetCard(card.id)),
  (card, mutate) =>
    void mutate(async (sync) => {
      if (!(await sync.duplicateCard(card.id))) toast(tr("reader_cards_full", "Card limit reached — remove one to add another."));
    }),
  (card, mutate) =>
    void mutate(async (sync) => {
      await sync.removeCard(card.id);
      toast(tr("reader_cards_removed", "Card removed."));
    }),
];

function cardMenuItems(): ActionMenuItem[] {
  return [
    { title: tr("reader_cards_reset", "Reset count") },
    { title: tr("reader_cards_duplicate", "Duplicate") },
    { title: tr("reader_cards_remove", "Remove card"), destructive: true },
  ];
}

function pressCard(card: HomeCard, mutate: Mutate): void {
  const path = cardPath(card);
  if (path !== null) {
    openRoute(path);
    return;
  }
  void mutate((sync) => sync.incrementCard(card.id));
}

function CardTitle(props: { card: HomeCard }): JSX.Element {
  return (
    <If
      when={props.card.kind === "zikr"}
      else={<Text class="text-base font-medium text-foreground line-clamp-1">{cardTitle(props.card)}</Text>}
    >
      <Text class="text-lg text-foreground line-clamp-1" style={{ fontFamily: QURAN_FONT, textAlign: "start" }}>
        {cardTitle(props.card)}
      </Text>
    </If>
  );
}

function CardRow(props: { card: () => HomeCard; mutate: Mutate }): JSX.Element {
  return (
    <View class="flex-row items-center gap-2 rounded-xl border border-border bg-card ps-4 pe-1" style={{ height: CARD_ROW_HEIGHT }}>
      <Pressable
        class="flex-1 flex-row items-center gap-4"
        style={{ height: CARD_ROW_HEIGHT }}
        accessibilityLabel={cardTitle(props.card())}
        onPress={() => pressCard(props.card(), props.mutate)}
      >
        <Text class="min-w-8 text-center text-xl font-semibold text-foreground">{String(props.card().count)}</Text>
        <View class="flex-1 gap-0.5">
          <CardTitle card={props.card()} />
          <Text class="text-sm text-muted-foreground line-clamp-1">
            {`${cardKindLabel(props.card().kind)} · ${cardProgress(props.card())}`}
          </Text>
        </View>
      </Pressable>
      <PlatformButton
        variant="tinted"
        title="+1"
        testID={`card-plus-${props.card().id}`}
        onPress={() => void props.mutate((sync) => sync.incrementCard(props.card().id))}
      />
      <NativeActionMenu
        label={tr("reader_cards_menu", "Card actions")}
        items={cardMenuItems()}
        onSelect={(choice) => CARD_ACTIONS[choice.index]?.(props.card(), props.mutate)}
      />
    </View>
  );
}

function customizeItems(widgets: readonly HomeWidget[]): ActionMenuItem[] {
  return orderedWidgetIds(widgets).map((id) => ({
    title: widgetTitle(id),
    children: [
      { title: tr("native_home_widget_show", "Show on Home"), checked: widgets.find((widget) => widget.id === id)?.visible ?? true },
      { title: tr("native_home_widget_up", "Move up") },
      { title: tr("native_home_widget_down", "Move down") },
    ],
  }));
}

export function HomeScreen(): JSX.Element {
  const cards = signal<HomeCard[]>([]);
  const widgets = signal<HomeWidget[]>([]);
  const place = signal<HeroPlace | null>(null);
  const verse = signal<DailyVerse | null>(null);
  const meaning = signal<string | null>(null);
  const verseFailed = signal(false);
  const refreshes = signal(0);
  let generation = 0;

  async function load(): Promise<void> {
    generation += 1;
    const mine = generation;
    try {
      const sync = getSync();
      const [nextCards, nextWidgets, nextPlace] = await Promise.all([sync.cards(), sync.layout(), loadHero(sync)]);
      if (mine !== generation) return;
      cards.set(decodeCards(nextCards));
      widgets.set(decodeWidgets(nextWidgets));
      place.set(nextPlace);
    } catch (error) {
      PlatformStore.report(error);
    }
  }

  async function loadVerse(): Promise<void> {
    try {
      const today = await loadDailyVerse();
      verse.set(today);
      verseFailed.set(false);
      if (today === null) return;
      const translated = decodeAyah(await EqQuran.readAyah(QuranStore.bundled(), today.surah, today.ayah));
      meaning.set(translated?.text ?? null);
    } catch (error) {
      PlatformStore.breadcrumb(`daily ayah unavailable: ${String(error)}`);
      verseFailed.set(true);
    }
  }

  const mutate: Mutate = async (run) => {
    try {
      await run(getSync());
    } catch (error) {
      PlatformStore.report(error);
      toast(tr("native_home_action_failed", "That didn't work. Try again."));
    }
    refreshes.update((n) => n + 1);
  };

  async function moveWidget(id: HomeWidgetId, direction: number): Promise<void> {
    const steps = stepsToNeighbour(widgets(), id, direction);
    await mutate(async (sync) => {
      for (let step = 0; step < steps; step += 1) await sync.moveWidget(id, direction);
    });
  }

  function customize(choice: ActionMenuChoice): void {
    const id = orderedWidgetIds(widgets())[choice.index];
    if (id === undefined) return;
    if (choice.child === 0) {
      void mutate((sync) => sync.toggleWidget(id));
      return;
    }
    if (choice.child === 1) void moveWidget(id, -1);
    if (choice.child === 2) void moveWidget(id, 1);
  }

  effect(() => {
    if (!SyncStore.ready()) return;
    refreshes();
    void load();
  });
  void loadVerse();

  const sections = computed(() => visibleSections(widgets()));
  const showCards = computed(() => cardsVisible(widgets()));
  const rows = computed(() => (showCards() ? cards() : []));
  const wide = computed(() => windowSize().width >= WIDE_MIN);
  const primaryIds = computed(() => sections().filter((id) => id === "continue-reading"));
  const secondaryIds = computed(() => sections().filter((id) => id !== "continue-reading"));
  const sectionData = (): Omit<SectionProps, "id"> => ({
    place: place(),
    verse: verse(),
    meaning: meaning(),
    failed: verseFailed(),
  });

  return (
    <List
      each={rows()}
      keyExtractor={(card) => card.id}
      estimatedItemSize={CARD_ROW_HEIGHT}
      class="flex-1 bg-background"
      contentClass={wide() ? "gap-3 px-8 pt-2" : "gap-3 px-4"}
      footer={<View style={{ height: tabBarBottomInset(activeTabHidesBar(), isDesktopLayout()) }} />}
      testID="home-list"
      header={
        <View class="gap-7 pb-1">
          <View class={wide() ? "w-full max-w-2xl gap-6 self-center" : "gap-6"}>
            <Opening />
            <SearchBar items={customizeItems(widgets())} onCustomize={customize} />
            <OftenOpened />
          </View>
          <If
            when={wide()}
            else={<SectionColumn ids={sections()} data={sectionData()} browse library />}
          >
            <View class="flex-row items-start gap-8">
              <SectionColumn ids={primaryIds()} data={sectionData()} browse={false} library />
              <SectionColumn ids={secondaryIds()} data={sectionData()} browse library={false} />
            </View>
          </If>
          <If when={showCards()}>
            <CardsHeader cards={cards()} mutate={mutate} />
          </If>
        </View>
      }
      empty={
        <If when={showCards()}>
          <Text class="px-1 text-sm text-muted-foreground">
            {tr("reader_cards_empty", "Pin surahs, verses, ranges and zikr — they'll gather here.")}
          </Text>
        </If>
      }
    >
      {(card) => <CardRow card={card} mutate={mutate} />}
    </List>
  );
}
