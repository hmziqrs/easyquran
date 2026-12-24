import type { JSX } from "nsh";
import { computed, effect, List, signal, Text, View } from "nsh";
import { EqQuran } from "eq-native";
import { toast } from "shadcn-nsh/toast";

import { getSync, PlatformStore, QuranStore, SyncStore, tr } from "../../stores/app";
import { ArabicAyah, NativeActionMenu, PlatformButton, plainSegments } from "../../ui";
import { trArgs } from "../browse/copy";
import { asRecord, decodeAyahs, globalIndex, openPath, surahName, type AyahText } from "../browse/data";
import { cardPath, cardProgress, cardTitle, decodeCards, newCardId, nextZikrCard, type HomeCard } from "../home/model";
import { snippetFor, type Snippet, type SnippetRef } from "./snippets";

interface ZikrVerse {
  key: string;
  surah: number;
  ayah: number;
  arabic: string;
  meaning: string | null;
}

async function readRef(ref: SnippetRef, arabicId: string, translationId: string | null): Promise<ZikrVerse[]> {
  const from = globalIndex(ref.surah, ref.ayahStart);
  const to = globalIndex(ref.surah, ref.ayahEnd);
  if (from === null || to === null) return [];
  const arabic = decodeAyahs(asAyahs(await EqQuran.readRange(arabicId, from, to)));
  const meanings = translationId === null ? [] : decodeAyahs(asAyahs(await EqQuran.readRange(translationId, from, to)));
  return arabic.map((verse) => ({
    key: `${verse.surah}:${verse.ayah}`,
    surah: verse.surah,
    ayah: verse.ayah,
    arabic: verse.text,
    meaning: meaningOf(meanings, verse),
  }));
}

function asAyahs(range: unknown): unknown {
  return asRecord(range)?.["ayahs"] ?? [];
}

function meaningOf(meanings: readonly AyahText[], verse: AyahText): string | null {
  return meanings.find((entry) => entry.surah === verse.surah && entry.ayah === verse.ayah)?.text ?? null;
}

const TARGET_STEPS: readonly number[] = [3, 7, 10, 33, 100];

function VerseRow(props: { verse: () => ZikrVerse }): JSX.Element {
  return (
    <View class="gap-2 border-b border-border py-3">
      <ArabicAyah segments={plainSegments(props.verse().arabic)} number={props.verse().ayah} size={26} />
      <If when={props.verse().meaning}>
        {(meaning) => <Text class="text-sm text-foreground">{meaning()}</Text>}
      </If>
      <Text class="text-xs text-muted-foreground">{`${surahName(props.verse().surah)} ${props.verse().key}`}</Text>
    </View>
  );
}

function RecitePanel(props: {
  card: HomeCard;
  next: HomeCard | null;
  onIncrement: () => void;
  onReset: () => void;
}): JSX.Element {
  const nextLabel = computed(() => {
    if (props.next === null) return tr("reader_zikr_all_done", "You've finished every card on your list.");
    return trArgs("reader_zikr_next", "Next: {title}", { title: cardTitle(props.next) });
  });
  return (
    <View class="gap-3 rounded-lg border border-border bg-card p-4" testID="zikr-recite">
      <Text class="text-lg font-semibold text-foreground">{cardProgress(props.card)}</Text>
      <View class="flex-row gap-2">
        <PlatformButton
          title={tr("reader_cards_plus_one", "Recite once")}
          testID="zikr-plus"
          onPress={() => props.onIncrement()}
        />
        <PlatformButton variant="tinted" title={tr("reader_cards_reset", "Reset count")} onPress={() => props.onReset()} />
      </View>
      <PlatformButton
        variant="plain"
        title={nextLabel()}
        disabled={props.next === null}
        onPress={() => openPath(props.next === null ? null : cardPath(props.next))}
      />
    </View>
  );
}

function AddCardPanel(props: { onAdd: (target: number | null) => void }): JSX.Element {
  return (
    <View class="flex-row items-center gap-2 rounded-lg border border-border bg-card p-4">
      <Text class="flex-1 text-sm text-foreground">{tr("reader_cards_add", "Add card")}</Text>
      <PlatformButton title={tr("reader_zikr_add_confirm", "Add")} testID="zikr-add" onPress={() => props.onAdd(null)} />
      <NativeActionMenu
        symbol="target"
        label={tr("reader_cards_set_target", "Set a target")}
        title={tr("reader_cards_target_label", "Target (optional)")}
        items={TARGET_STEPS.map((step) => ({ title: String(step) }))}
        onSelect={(choice) => props.onAdd(TARGET_STEPS[choice.index] ?? null)}
      />
    </View>
  );
}

function ZikrHeader(props: {
  snippet: Snippet;
  card: HomeCard | null;
  next: HomeCard | null;
  failed: boolean;
  onIncrement: () => void;
  onReset: () => void;
  onAdd: (target: number | null) => void;
}): JSX.Element {
  return (
    <View class="gap-3 pb-2">
      <Text class="text-2xl font-semibold text-foreground">{props.snippet.title}</Text>
      <Text class="text-sm text-muted-foreground">{props.snippet.description}</Text>
      <If when={props.card} else={<AddCardPanel onAdd={props.onAdd} />}>
        {(card) => <RecitePanel card={card()} next={props.next} onIncrement={props.onIncrement} onReset={props.onReset} />}
      </If>
      <If when={props.failed}>
        <Text class="text-sm text-destructive">{tr("reader_offline_title", "You are offline")}</Text>
      </If>
    </View>
  );
}

export interface AzkarItemProps {
  slug: string;
  sourceId: string | null;
}

export function AzkarItem(props: AzkarItemProps): JSX.Element {
  const snippet = snippetFor(props.slug);
  const verses = signal<ZikrVerse[]>([]);
  const failed = signal(false);
  const cards = signal<HomeCard[]>([]);
  const refreshes = signal(0);

  async function loadVerses(found: Snippet): Promise<void> {
    try {
      const arabicId = QuranStore.defaultSource();
      const groups = await Promise.all(found.refs.map((ref) => readRef(ref, arabicId, props.sourceId)));
      verses.set(groups.flat());
      failed.set(false);
    } catch (error) {
      PlatformStore.breadcrumb(`zikr text unavailable: ${String(error)}`);
      failed.set(true);
    }
  }

  async function loadCards(): Promise<void> {
    try {
      cards.set(decodeCards(await getSync().cards()));
    } catch (error) {
      PlatformStore.report(error);
    }
  }

  async function mutate(run: () => Promise<unknown>): Promise<void> {
    try {
      await run();
    } catch (error) {
      PlatformStore.report(error);
    }
    refreshes.update((n) => n + 1);
  }

  effect(() => {
    if (!SyncStore.ready()) return;
    SyncStore.version();
    refreshes();
    void loadCards();
  });
  if (snippet !== null) void loadVerses(snippet);

  const card = computed(() => cards().find((entry) => entry.kind === "snippet" && entry.slug === props.slug) ?? null);
  const next = computed(() => {
    const current = card();
    return nextZikrCard(cards(), current?.id ?? "", props.slug);
  });

  function add(target: number | null): void {
    void mutate(async () => {
      const added = await getSync().addCard({ id: newCardId(), kind: "snippet", slug: props.slug, sourceId: props.sourceId, target });
      toast(added ? tr("reader_cards_added", "Card added.") : tr("reader_cards_full", "Card limit reached — remove one to add another."));
    });
  }

  function increment(): void {
    const current = card();
    if (current === null) return;
    void mutate(() => getSync().incrementCard(current.id));
  }

  function reset(): void {
    const current = card();
    if (current === null) return;
    void mutate(() => getSync().resetCard(current.id));
  }

  if (snippet === null) {
    return (
      <View class="flex-1 items-center justify-center bg-background p-6">
        <Text class="text-sm text-muted-foreground">{tr("reader_cards_not_found", "Card not found. It may have been removed.")}</Text>
      </View>
    );
  }

  return (
    <List
      each={verses()}
      keyExtractor={(verse) => verse.key}
      class="flex-1 bg-background"
      contentClass="px-4 pb-8 pt-3"
      testID="zikr-verses"
      header={
        <ZikrHeader
          snippet={snippet}
          card={card()}
          next={next()}
          failed={failed()}
          onIncrement={increment}
          onReset={reset}
          onAdd={add}
        />
      }
    >
      {(verse) => <VerseRow verse={verse} />}
    </List>
  );
}
