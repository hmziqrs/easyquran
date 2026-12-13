import type { JSX } from "nsh";
import { computed, effect, List, Scroll, signal, Text, View, windowSize } from "nsh";
import { EqQuran, EqRoutes, EqShare, type EqSync } from "eq-native";
import { Share } from "nsh-extra";
import { Pressable } from "shadcn-nsh/pressable";
import { colors } from "shadcn-nsh/theme";
import { toast } from "shadcn-nsh/toast";

import { activeTabHidesBar, isDesktopLayout, openRoute } from "../../shell/router";
import { getSync, PlatformStore, QuranStore, SyncStore, tr } from "../../stores/app";
import {
  ArabicAyah,
  Icon,
  NativeActionMenu,
  PlatformButton,
  plainSegments,
  symbolIcon,
  tabBarBottomInset,
  type ActionMenuChoice,
  type ActionMenuItem,
} from "../../ui";
import { trArgs } from "../browse/copy";
import { asRecord, decodeAyah, numberOf, openPath, surahInfo, surahName, verseLabel } from "../browse/data";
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

type Mutate = (run: (sync: EqSync) => Promise<unknown>) => Promise<void>;

interface QuickLink {
  id: string;
  label: () => string;
  path: string;
}

function surahLink(num: number): QuickLink {
  const path = EqRoutes.surahPath(num) ?? `/${num}`;
  return { id: path.slice(1), label: () => surahName(num), path };
}

const QUICK_LINKS: readonly QuickLink[] = [
  surahLink(18),
  surahLink(36),
  surahLink(67),
  { id: "surah", label: () => tr("reader_index_surahs_title", "Surahs"), path: "/surah" },
  { id: "juz", label: () => tr("reader_index_juz_title", "Juz"), path: "/juz" },
  { id: "pages", label: () => tr("reader_index_pages_title", "Pages"), path: "/pages" },
  { id: "azkar", label: () => tr("native_route_azkar", "Azkar"), path: "/azkar" },
];

interface LibraryLink {
  id: string;
  key: string;
  fallback: string;
  noteKey: string;
  noteFallback: string;
  path: string;
}

const LIBRARY_LINKS: readonly LibraryLink[] = [
  {
    id: "bookmarks",
    key: "nav_bookmarks",
    fallback: "Bookmarks",
    noteKey: "native_home_library_bookmarks_note",
    noteFallback: "Saved verses and folders",
    path: "/bookmarks",
  },
  {
    id: "notes",
    key: "nav_notes",
    fallback: "Notes",
    noteKey: "native_home_library_notes_note",
    noteFallback: "Your reflections",
    path: "/bookmarks/notes",
  },
  {
    id: "history",
    key: "nav_history",
    fallback: "History",
    noteKey: "native_home_library_history_note",
    noteFallback: "Where you've been reading",
    path: "/bookmarks/history",
  },
  {
    id: "downloads",
    key: "native_home_library_offline",
    fallback: "Offline Packs",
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

function SectionTitle(props: { title: string; children?: JSX.Element }): JSX.Element {
  return (
    <View class="min-h-8 flex-row items-center justify-between gap-2 px-1">
      <Text role="header" class="text-xs font-semibold uppercase tracking-widest text-muted-foreground">
        {props.title}
      </Text>
      {props.children}
    </View>
  );
}

function SearchPill(): JSX.Element {
  return (
    <Pressable
      class="h-11 flex-row items-center gap-2.5 rounded-full border border-border bg-muted px-4"
      accessibilityLabel={tr("landing_search_label", "Search the Qur'an")}
      testID="home-search"
      onPress={() => openRoute("/search")}
    >
      <Icon icon={symbolIcon("magnifyingglass")} size={16} tint={colors.mutedForeground} />
      <Text class="flex-1 text-sm text-muted-foreground line-clamp-1">
        {tr("landing_search_placeholder", "Try “Al-Kahf”, “Ya-Sin”, or “2:255”…")}
      </Text>
    </Pressable>
  );
}

function QuickJump(): JSX.Element {
  return (
    <Scroll horizontal class="-mx-4" contentClass="flex-row gap-2 px-4 py-1" testID="home-quick-jump">
      <Each of={QUICK_LINKS} key={(link) => link.id}>
        {(link) => (
          <Pressable
            class="h-9 justify-center rounded-full border border-border bg-card px-4"
            accessibilityLabel={link().label()}
            testID={`home-link-${link().id}`}
            onPress={() => openRoute(link().path)}
          >
            <Text class="text-sm font-medium text-foreground">{link().label()}</Text>
          </Pressable>
        )}
      </Each>
    </Scroll>
  );
}

function ProgressBar(props: { value: number }): JSX.Element {
  const percent = (): number => Math.round(Math.min(1, Math.max(0, props.value)) * 100);
  return (
    <View class="h-1.5 w-full overflow-hidden rounded-full bg-muted" accessibilityLabel={`${percent()}%`}>
      <View class="h-full rounded-full bg-primary" style={{ width: `${percent()}%` }} />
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

function HeroCard(props: {
  eyebrow: string;
  arabic: string;
  title: string;
  subtitle: string;
  progress: number | null;
  caption: string;
  action: string;
  path: string;
  testID: string;
}): JSX.Element {
  return (
    <Pressable
      class="gap-4 rounded-2xl border border-border bg-card p-5"
      accessibilityLabel={`${props.eyebrow}: ${props.title}`}
      testID={props.testID}
      onPress={() => openRoute(props.path)}
    >
      <View class="flex-row items-center justify-between gap-3">
        <Text class="text-xs font-semibold uppercase tracking-widest text-primary">{props.eyebrow}</Text>
        <If when={props.arabic}>
          {(arabic) => (
            <Text
              class="text-2xl text-foreground"
              style={{ fontFamily: "kfgqpc_hafs_uthmanic_script", writingDirection: "rtl" }}
            >
              {arabic()}
            </Text>
          )}
        </If>
      </View>
      <View class="gap-1">
        <Text class="text-2xl font-semibold text-foreground line-clamp-1">{props.title}</Text>
        <If when={props.subtitle}>
          <Text class="text-sm text-muted-foreground line-clamp-1">{props.subtitle}</Text>
        </If>
      </View>
      <If when={props.progress !== null}>
        <View class="gap-2">
          <ProgressBar value={props.progress ?? 0} />
          <Text class="text-xs text-muted-foreground">{props.caption}</Text>
        </View>
      </If>
      <View class="flex-row pt-1">
        <PlatformButton variant="filled" symbol="book.closed" title={props.action} onPress={() => openRoute(props.path)} />
      </View>
    </Pressable>
  );
}

function ContinueReading(props: { place: HeroPlace | null }): JSX.Element {
  const startPath = EqRoutes.surahPath(1) ?? "/1";
  return (
    <If
      when={props.place}
      else={
        <HeroCard
          eyebrow={tr("native_home_start_eyebrow", "Begin reading")}
          arabic={surahInfo(1)?.arabic ?? ""}
          title={surahName(1)}
          subtitle={surahInfo(1)?.meaning ?? ""}
          progress={null}
          caption=""
          action={tr("native_home_start", "Start")}
          path={startPath}
          testID="home-start"
        />
      }
    >
      {(place) => (
        <HeroCard
          eyebrow={widgetTitle("continue-reading")}
          arabic={place().surah === null ? "" : (surahInfo(place().surah ?? 1)?.arabic ?? "")}
          title={place().surah === null ? place().label : surahName(place().surah ?? 1)}
          subtitle={place().surah === null ? "" : (surahInfo(place().surah ?? 1)?.meaning ?? "")}
          progress={place().surah === null ? null : heroProgress(place())}
          caption={heroCaption(place())}
          action={tr("native_home_continue", "Continue")}
          path={place().path}
          testID="home-continue"
        />
      )}
    </If>
  );
}

async function shareVerse(verse: DailyVerse, meaning: string | null): Promise<void> {
  const link = EqShare.verseLink(verse.surah, verse.ayah, null);
  const body = [verse.text ?? "", meaning ?? ""].filter((part) => part !== "").join("\n\n");
  try {
    await Share.show({ title: EqShare.verseRef(verse.surah, verse.ayah), text: EqShare.verseShareText(body, verse.surah, verse.ayah, link) });
  } catch (error) {
    PlatformStore.breadcrumb(`daily ayah share failed: ${String(error)}`);
  }
}

function DailyAyahWidget(props: { verse: DailyVerse | null; meaning: string | null; failed: boolean }): JSX.Element {
  return (
    <View class="gap-3" testID="home-daily-ayah">
      <SectionTitle title={widgetTitle("daily-ayah")} />
      <View class="gap-4 rounded-3xl border border-border bg-card p-5">
        <If when={props.failed}>
          <Text class="text-sm text-muted-foreground">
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
                {(meaning) => <Text class="text-base leading-relaxed text-foreground">{meaning()}</Text>}
              </If>
              <View class="flex-row items-center gap-2 border-t border-border pt-3">
                <Text class="flex-1 text-xs font-medium text-muted-foreground line-clamp-1">
                  {verseLabel(verse().surah, verse().ayah)}
                </Text>
                <PlatformButton
                  variant="plain"
                  symbol="square.and.arrow.up"
                  title={tr("reader_share", "Share")}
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
      <View class={props.last ? "min-h-14 flex-row items-center gap-3 px-4 py-2.5" : "min-h-14 flex-row items-center gap-3 border-b border-border px-4 py-2.5"}>
        <View class="flex-1 gap-0.5">
          <Text class="text-base text-foreground">{tr(props.link.key, props.link.fallback)}</Text>
          <Text class="text-xs text-muted-foreground line-clamp-1">{tr(props.link.noteKey, props.link.noteFallback)}</Text>
        </View>
        <Text class="text-lg text-muted-foreground">›</Text>
      </View>
    </Pressable>
  );
}

function Library(): JSX.Element {
  return (
    <View class="gap-3" testID="home-library">
      <SectionTitle title={tr("native_home_library", "Library")} />
      <View class="overflow-hidden rounded-2xl border border-border bg-card">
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
  "daily-ayah": (props) => <DailyAyahWidget verse={props.verse} meaning={props.meaning} failed={props.failed} />,
};

function HomeSection(props: SectionProps): JSX.Element {
  return SECTION_VIEWS[props.id](props);
}

function SectionColumn(props: { ids: readonly SectionProps["id"][]; data: Omit<SectionProps, "id">; library: boolean }): JSX.Element {
  return (
    <View class="flex-1 gap-6">
      <Each of={props.ids}>
        {(id) => (
          <HomeSection id={id()} place={props.data.place} verse={props.data.verse} meaning={props.data.meaning} failed={props.data.failed} />
        )}
      </Each>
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
      <SectionTitle title={widgetTitle("cards")}>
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
      </SectionTitle>
      <If when={props.cards.length > 0}>
        <Pressable
          class="rounded-md bg-muted px-3 py-2"
          accessibilityLabel={nextLabel()}
          testID="home-next-zikr"
          onPress={() => openPath(nextPath())}
        >
          <Text class="text-sm text-foreground line-clamp-1">{nextLabel()}</Text>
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

function CardRow(props: { card: () => HomeCard; mutate: Mutate }): JSX.Element {
  return (
    <View class="flex-row items-center gap-2 rounded-lg border border-border bg-card px-3" style={{ height: CARD_ROW_HEIGHT }}>
      <Pressable
        class="flex-1 justify-center"
        style={{ height: CARD_ROW_HEIGHT }}
        accessibilityLabel={cardTitle(props.card())}
        onPress={() => pressCard(props.card(), props.mutate)}
      >
        <View class="gap-0.5">
          <Text class="text-xs text-muted-foreground line-clamp-1">{cardKindLabel(props.card().kind)}</Text>
          <Text class="text-sm font-medium text-foreground line-clamp-1">{cardTitle(props.card())}</Text>
          <Text class="text-xs text-muted-foreground line-clamp-1">{cardProgress(props.card())}</Text>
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
      class="flex-1 bg-background"
      contentClass={wide() ? "gap-2 px-6 pt-4" : "gap-2 px-4 pt-3"}
      footer={<View style={{ height: tabBarBottomInset(activeTabHidesBar(), isDesktopLayout()) }} />}
      testID="home-list"
      header={
        <View class="gap-6 pb-2">
          <View class="flex-row items-center gap-2">
            <View class="flex-1">
              <SearchPill />
            </View>
            <NativeActionMenu
              label={tr("native_home_customize", "Customize Home")}
              items={customizeItems(widgets())}
              testID="home-customize"
              onSelect={customize}
            />
          </View>
          <QuickJump />
          <If
            when={wide()}
            else={<SectionColumn ids={sections()} data={sectionData()} library />}
          >
            <View class="flex-row items-start gap-6">
              <SectionColumn ids={primaryIds()} data={sectionData()} library />
              <SectionColumn ids={secondaryIds()} data={sectionData()} library={false} />
            </View>
          </If>
          <If when={showCards()}>
            <CardsHeader cards={cards()} mutate={mutate} />
          </If>
        </View>
      }
      empty={
        <If when={showCards()}>
          <Text class="text-sm text-muted-foreground">
            {tr("reader_cards_empty", "Pin surahs, verses, ranges and zikr — they'll gather here.")}
          </Text>
        </If>
      }
    >
      {(card) => <CardRow card={card} mutate={mutate} />}
    </List>
  );
}
