import type { JSX } from "nsh";
import { computed, effect, List, Scroll, signal, Text, View } from "nsh";
import type { EqSync } from "eq-native";
import { Pressable } from "shadcn-nsh/pressable";
import { toast } from "shadcn-nsh/toast";

import { openRoute } from "../../shell/router";
import { getSync, PlatformStore, SyncStore, tr } from "../../stores/app";
import {
  ArabicAyah,
  NativeActionMenu,
  PlatformButton,
  plainSegments,
  type ActionMenuChoice,
  type ActionMenuItem,
} from "../../ui";
import { trArgs } from "../browse/copy";
import { openPath, verseLabel } from "../browse/data";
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
  type ReadingPlace,
} from "./model";

const CARD_ROW_HEIGHT = 72;

type Mutate = (run: (sync: EqSync) => Promise<unknown>) => Promise<void>;

interface QuickLink {
  key: string;
  fallback: string;
  path: string;
}

const QUICK_LINKS: readonly QuickLink[] = [
  { key: "reader_index_surahs_title", fallback: "Surahs", path: "/surah" },
  { key: "reader_index_juz_title", fallback: "Juz", path: "/juz" },
  { key: "reader_index_pages_title", fallback: "Pages", path: "/pages" },
  { key: "native_route_azkar", fallback: "Azkar", path: "/azkar" },
  { key: "daily_ayah_heading", fallback: "Ayah of the day", path: "/daily-ayah" },
];

function visibleSections(widgets: readonly HomeWidget[]): SectionProps["id"][] {
  if (widgets.length === 0) return ["continue-reading"];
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
    <View class="flex-row items-center justify-between gap-2 pt-2">
      <Text class="text-xs font-medium uppercase text-muted-foreground">{props.title}</Text>
      {props.children}
    </View>
  );
}

function SearchPill(): JSX.Element {
  return (
    <Pressable
      class="h-11 flex-row items-center rounded-full border border-border bg-card px-4"
      accessibilityLabel={tr("landing_search_label", "Search the Qur'an")}
      testID="home-search"
      onPress={() => openRoute("/search")}
    >
      <Text class="text-base text-muted-foreground line-clamp-1">
        {tr("landing_search_placeholder", "Try “Al-Kahf”, “Ya-Sin”, or “2:255”…")}
      </Text>
    </Pressable>
  );
}

function QuickLinks(): JSX.Element {
  return (
    <Scroll horizontal class="-mx-4" contentClass="flex-row gap-2 px-4 py-1">
      <Each of={QUICK_LINKS}>
        {(link) => (
          <PlatformButton
            variant="tinted"
            title={tr(link().key, link().fallback)}
            testID={`home-link-${link().path.slice(1)}`}
            onPress={() => openRoute(link().path)}
          />
        )}
      </Each>
    </Scroll>
  );
}

function ContinueReading(props: { place: ReadingPlace | null }): JSX.Element {
  return (
    <If when={props.place}>
      {(place) => (
        <Pressable
          class="gap-1 rounded-lg border border-border bg-card p-4"
          accessibilityLabel={place().label}
          testID="home-continue"
          onPress={() => openRoute(place().path)}
        >
          <View class="gap-1">
            <Text class="text-xs font-medium uppercase text-muted-foreground">{widgetTitle("continue-reading")}</Text>
            <Text class="text-base font-medium text-foreground">{place().label}</Text>
          </View>
        </Pressable>
      )}
    </If>
  );
}

function DailyAyahWidget(props: { verse: DailyVerse | null; failed: boolean }): JSX.Element {
  return (
    <View class="gap-2 rounded-lg border border-border bg-card p-4">
      <SectionTitle title={widgetTitle("daily-ayah")}>
        <PlatformButton
          variant="plain"
          title={tr("reader_widget_daily_ayah_open", "Open")}
          onPress={() => openRoute("/daily-ayah")}
        />
      </SectionTitle>
      <If when={props.failed}>
        <Text class="text-sm text-muted-foreground">
          {tr("reader_widget_daily_ayah_unavailable", "Couldn't load today's ayah. Check your connection.")}
        </Text>
      </If>
      <If when={props.verse}>
        {(verse) => (
          <View class="gap-2">
            <If when={verse().text}>
              {(text) => <ArabicAyah segments={plainSegments(text())} number={verse().ayah} size={24} />}
            </If>
            <Text class="text-xs text-muted-foreground">{verseLabel(verse().surah, verse().ayah)}</Text>
          </View>
        )}
      </If>
    </View>
  );
}

interface SectionProps {
  id: Exclude<HomeWidgetId, "cards">;
  place: ReadingPlace | null;
  verse: DailyVerse | null;
  failed: boolean;
}

const SECTION_VIEWS: Record<SectionProps["id"], (props: SectionProps) => JSX.Element> = {
  "continue-reading": (props) => <ContinueReading place={props.place} />,
  "daily-ayah": (props) => <DailyAyahWidget verse={props.verse} failed={props.failed} />,
};

function HomeSection(props: SectionProps): JSX.Element {
  return SECTION_VIEWS[props.id](props);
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
  const place = signal<ReadingPlace | null>(null);
  const verse = signal<DailyVerse | null>(null);
  const verseFailed = signal(false);
  const refreshes = signal(0);
  let generation = 0;

  async function load(): Promise<void> {
    generation += 1;
    const mine = generation;
    try {
      const sync = getSync();
      const [nextCards, nextWidgets, nextPlace] = await Promise.all([sync.cards(), sync.layout(), readingPlace()]);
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
      verse.set(await loadDailyVerse());
      verseFailed.set(false);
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

  return (
    <List
      each={rows()}
      keyExtractor={(card) => card.id}
      class="flex-1 bg-background"
      contentClass="gap-2 px-4 pb-8 pt-3"
      testID="home-list"
      header={
        <View class="gap-4 pb-2">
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
          <QuickLinks />
          <Each of={sections()}>
            {(id) => <HomeSection id={id()} place={place()} verse={verse()} failed={verseFailed()} />}
          </Each>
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
