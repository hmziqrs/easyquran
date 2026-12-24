import { computed, effect, lifecycle, List, signal, Text, untracked, View, type ListRef } from "nsh";
import { EqQuran, type ReaderRoute } from "eq-native";
import { NativeIconButton, PlatformButton, PlatformSegmented, PlatformSwitch } from "../../ui";
import { currentRoute, replaceRoute, openRoute } from "../../shell/router";
import { getSync, PlatformStore, QuranStore, SyncStore, tr } from "../../stores/app";
import { resumeThreadOf, type ResumeThread } from "../../stores/entry";
import { audioAvailable, currentAyah, playFrom, RepeatSheetState } from "../audio";
import { isArabicSource, trArgs } from "./data";
import { copyVerse, editNote, shareVerseCard, shareVerseText, toggleBookmark } from "./actions";
import { buildRows, loadScope, neighbourPath, retargetPath, rowIndexOf, type Failure, type LoadedScope } from "./model";
import { ARABIC_SIZE } from "../settings/prefs";
import { ReaderPrefs, type ReaderMode } from "./prefs";
import { READING_COLUMN, renderRow, type RowContext, type VerseAction } from "./ReaderRows";
import { createSheetState } from "./sheets";
import { TafsirSheet } from "./TafsirSheet";
import { TranslationSheet } from "./TranslationSheet";
import { WordsSheet } from "./WordsSheet";
import { TAJWEED_SOURCE } from "./data";
import { createReadingTracker, enterReader } from "./tracking";

type LoadState = { phase: "loading" } | { phase: "ready"; scope: LoadedScope } | { phase: "failed"; failure: Failure; message: string };

const MODES: readonly ReaderMode[] = ["verse", "reading"];
const RESUMED_NOTICE_MS = 9_000;

function laneIds(route: ReaderRoute): string[] {
  const ids: string[] = [];
  for (const id of [route.sourceId ?? null, ...(route.more ?? [])]) {
    if (id === null || id === "" || isArabicSource(id) || ids.includes(id)) continue;
    ids.push(id);
  }
  return ids;
}

function failureText(failure: Failure): string {
  if (failure === "notDownloaded") return tr("reader_offline_data_unavailable", "This text isn't on your device yet.");
  if (failure === "network") return tr("reader_network_unavailable", "Couldn't reach the network.");
  return tr("reader_offline_title", "Couldn't open this text.");
}

export function ReaderScreen(props: { route: ReaderRoute; path?: string }) {
  const route = props.route;
  const path = props.path ?? null;
  const lanes = laneIds(route);
  const primaryLane = lanes[0] ?? null;
  const mode = signal<ReaderMode>(route.mode ?? "verse");
  const load = signal<LoadState>({ phase: "loading" });
  const notice = signal<string | null>(null);
  const sheets = createSheetState();
  let loadToken = 0;

  effect(() => {
    QuranStore.installed();
    const arabic = ReaderPrefs.tajweed() ? TAJWEED_SOURCE : EqQuran.defaultSource();
    loadToken += 1;
    const mine = loadToken;
    load.set({ phase: "loading" });
    loadScope(route.kind, route.number, arabic, lanes).then(
      (result) => {
        if (mine !== loadToken) return;
        if (result.ok) {
          load.set({ phase: "ready", scope: result.scope });
          return;
        }
        load.set({ phase: "failed", failure: result.failure, message: result.message });
      },
      () => {
        if (mine === loadToken) load.set({ phase: "failed", failure: "data", message: "" });
      },
    );
  });

  const scope = computed<LoadedScope | null>(() => {
    const state = load();
    if (state.phase !== "ready") return null;
    return state.scope;
  });
  const failure = computed<{ failure: Failure; message: string } | null>(() => {
    const state = load();
    if (state.phase !== "failed") return null;
    return { failure: state.failure, message: state.message };
  });
  const rows = computed(() => buildRows(scope(), mode()));
  const initialIndex = (): number => {
    if (route.ayah === null || route.ayah === undefined) return 0;
    const surah = route.kind === "surah" ? route.number : (scope()?.groups[0]?.surah ?? 1);
    return Math.max(0, rowIndexOf(rows(), surah, route.ayah));
  };

  const resumed = signal<ResumeThread | null>(null);
  let list: ListRef | undefined;
  let entered = false;
  const tracker = createReadingTracker({
    anchored: route.kind === "surah",
    sourceId: () => primaryLane ?? untracked(scope)?.arabicSource ?? null,
  });
  const active = computed(() => path !== null && currentRoute() === path);

  const scrollTo = (surah: number, ayah: number): void => {
    const index = rowIndexOf(rows(), surah, ayah);
    if (index < 0) return;
    tracker.hold();
    list?.scrollToIndex({ index, animated: false });
  };

  const enter = async (loaded: LoadedScope): Promise<void> => {
    const first = loaded.groups[0]?.verses[0];
    if (first === undefined || path === null) return;
    const thread = await enterReader({
      path,
      kind: route.kind,
      number: route.number,
      surah: route.kind === "surah" ? route.number : first.surah,
      ayah: route.ayah ?? first.ayah,
      exact: route.kind === "surah" && route.ayah !== null && route.ayah !== undefined,
      sourceId: primaryLane ?? loaded.arabicSource,
    });
    if (entered) return;
    entered = true;
    if (thread === null) return;
    resumed.set(thread);
    scrollTo(thread.surah, thread.ayah);
  };

  const startOver = async (): Promise<void> => {
    resumed.set(null);
    try {
      const thread = resumeThreadOf(await getSync().startOver());
      if (thread !== null) scrollTo(thread.surah, thread.ayah);
    } catch (error) {
      PlatformStore.report(error);
    }
  };

  effect(() => {
    rows();
    untracked(() => tracker.reset());
  });

  effect(() => {
    const loaded = scope();
    if (loaded === null || !active() || lifecycle() === "background" || !SyncStore.ready()) return;
    const account = SyncStore.account();
    let live = true;
    untracked(() => enter(loaded)).then(
      () => {
        if (live) tracker.resume();
      },
      (error: unknown) => PlatformStore.report(error),
    );
    return () => {
      live = false;
      if (untracked(SyncStore.account) === account) {
        tracker.pause();
        return;
      }
      resumed.set(null);
      tracker.drop();
    };
  });

  effect(() => {
    if (resumed() === null) return;
    const timer = setTimeout(() => resumed.set(null), RESUMED_NOTICE_MS);
    return () => clearTimeout(timer);
  });

  const report = (message: string | null): void => {
    if (message !== null) notice.set(message);
  };
  const actionsFor = (verse: Parameters<RowContext["actions"]>[0], verseLanes: Parameters<RowContext["actions"]>[1]): VerseAction[] => [
    { title: tr("native_reader_bookmark", "Bookmark"), run: () => void toggleBookmark(verse, primaryLane).then(report) },
    { title: tr("native_reader_note", "Note"), run: () => void editNote(verse, primaryLane).then(report, () => undefined) },
    { title: tr("reader_translations_commentary", "Commentary"), run: () => sheets.open({ kind: "tafsir", verse }) },
    { title: tr("reader_word_transliteration", "Word by word"), run: () => sheets.open({ kind: "words", verse, lanes: [...verseLanes] }) },
    { title: tr("reader_share", "Share"), run: () => void shareVerseText(verse, verseLanes, primaryLane).then(report) },
    { title: tr("reader_share_format_image", "Share as image"), run: () => void shareVerseCard(verse, verseLanes, primaryLane).then(report) },
    { title: tr("reader_copy", "Copy"), run: () => void copyVerse(verse, verseLanes, primaryLane).then(report, () => undefined) },
    {
      title: tr("audio_repeat_title", "Repeat"),
      run: () => RepeatSheetState.show({ surah: verse.surah, from: verse.ayah, to: verse.ayah }),
    },
  ];

  const ctx: RowContext = {
    tajweed: () => ReaderPrefs.tajweed(),
    words: () => ReaderPrefs.words(),
    arabicSize: () => ReaderPrefs.arabicSize(),
    laneSize: () => ReaderPrefs.laneSize(),
    arabicFont: () => ReaderPrefs.arabicFont(),
    laneFont: (rtl) => ReaderPrefs.laneFont(rtl),
    playing: () => {
      const entry = currentAyah();
      if (entry === null) return null;
      return `${entry.surah}:${entry.ayah}`;
    },
    audio: () => audioAvailable(),
    play: (verse) => playFrom(verse.surah, verse.ayah),
    actions: actionsFor,
  };

  const pickTranslation = (id: string | null): void => {
    sheets.close();
    const path = retargetPath(route, id);
    if (path !== null) replaceRoute(path);
  };
  const goNeighbour = (delta: number): void => {
    const path = neighbourPath(route, delta);
    if (path !== null) replaceRoute(path);
  };
  const translationTitle = (): string => {
    if (lanes.length === 0) return tr("reader_translations_open", "Translations");
    return trArgs("native_reader_sources_count", "{count} translations", { count: lanes.length });
  };

  const header = (
    <View class="gap-4 px-5 pb-3 pt-4" style={READING_COLUMN}>
      <PlatformSegmented
        class="w-full"
        items={[tr("reader_ayah_by_ayah", "Ayah by ayah"), tr("reader_reading", "Reading")]}
        selected={MODES.indexOf(mode())}
        label={tr("reader_reading_mode", "Reading mode")}
        testID="reader-mode"
        onChange={(index) => mode.set(MODES[index] ?? "verse")}
      />
      <View class="flex-row flex-wrap items-center gap-x-5 gap-y-2">
        <View class="flex-row items-center gap-2">
          <PlatformSwitch
            on={ReaderPrefs.tajweed()}
            label={tr("settings_reading_script_tajweed", "Tajweed")}
            testID="reader-tajweed"
            onChange={(on) => ReaderPrefs.setTajweed(on)}
          />
          <Text class="text-sm text-foreground">{tr("settings_reading_script_tajweed", "Tajweed")}</Text>
        </View>
        <View class="flex-row items-center gap-2">
          <PlatformSwitch
            on={ReaderPrefs.words()}
            label={tr("reader_word_transliteration", "Transliteration")}
            testID="reader-words"
            onChange={(on) => ReaderPrefs.setWords(on)}
          />
          <Text class="text-sm text-foreground">{tr("reader_word_transliteration", "Transliteration")}</Text>
        </View>
      </View>
      <View class="flex-row items-center gap-2">
        <View class="flex-1">
          <PlatformButton
            variant="tinted"
            symbol="character.book.closed"
            title={translationTitle()}
            class="w-full"
            testID="reader-translations"
            onPress={() => sheets.open({ kind: "translations" })}
          />
        </View>
        <NativeIconButton
          variant="ghost"
          size="sm"
          symbol="textformat.size.smaller"
          label={tr("reader_smaller_arabic_text", "Smaller Arabic text")}
          onPress={() => ReaderPrefs.bumpArabic(-ARABIC_SIZE.step)}
        />
        <NativeIconButton
          variant="ghost"
          size="sm"
          symbol="textformat.size.larger"
          label={tr("reader_larger_arabic_text", "Larger Arabic text")}
          onPress={() => ReaderPrefs.bumpArabic(ARABIC_SIZE.step)}
        />
      </View>
      <If when={scope()?.fellBack === true}>
        <Text class="text-xs text-muted-foreground">{tr("native_reader_script_fallback_short", "Showing the built-in script.")}</Text>
      </If>
      <If when={(scope()?.failedLanes.length ?? 0) > 0}>
        <Text class="text-xs text-muted-foreground">{tr("reader_range_translation_unavailable", "A translation couldn't load.")}</Text>
      </If>
      <If when={notice()}>
        {(message) => (
          <View class="flex-row items-center gap-2 rounded-xl bg-muted px-4 py-2.5" testID="reader-notice">
            <Text class="flex-1 text-sm text-foreground">{message()}</Text>
            <NativeIconButton variant="ghost" size="sm" symbol="xmark" label={tr("reader_dismiss_notification", "Dismiss")} onPress={() => notice.set(null)} />
          </View>
        )}
      </If>
    </View>
  );

  const footer = (
    <View class="flex-row justify-between gap-3 px-5 pb-40 pt-6" style={READING_COLUMN}>
      <PlatformButton variant="gray" title={tr("reader_prev_surah", "Previous")} onPress={() => goNeighbour(-1)} />
      <PlatformButton variant="gray" title={tr("reader_next_surah", "Next")} onPress={() => goNeighbour(1)} />
    </View>
  );

  return (
    <View class="flex-1 bg-background" testID="reader-screen">
      <If when={failure()}>
        {(current) => (
          <View class="flex-1 items-center justify-center gap-3 p-6" testID="reader-failed">
            <Text class="text-center text-base text-foreground">{failureText(current().failure)}</Text>
            <Text class="text-center text-xs text-muted-foreground" testID="reader-failed-detail">
              {current().message}
            </Text>
            <PlatformButton title={tr("downloads_title", "Downloads")} onPress={() => openRoute("/downloads")} />
          </View>
        )}
      </If>
      <If when={load().phase === "loading"}>
        <View class="flex-1 items-center justify-center" testID="reader-loading">
          <Text class="text-sm text-muted-foreground">{tr("reader_share_loading", "Loading…")}</Text>
        </View>
      </If>
      <If when={resumed()}>
        <View class="mx-4 mt-2 flex-row items-center gap-2 rounded-xl border border-border px-4 py-2" testID="reader-resumed">
          <Text class="flex-1 text-sm text-foreground">{tr("reader_threads_resumed", "Picked up where you left off")}</Text>
          <PlatformButton variant="gray" title={tr("reader_threads_start_over", "Start over")} onPress={() => void startOver()} />
          <NativeIconButton variant="ghost" size="sm" symbol="xmark" label={tr("reader_threads_close", "Close")} onPress={() => resumed.set(null)} />
        </View>
      </If>
      <If when={scope()}>
        <List
          ref={(node: ListRef) => {
            list = node;
          }}
          onViewableItemsChange={(info) => tracker.viewable(info.viewableItems)}
          each={rows()}
          keyExtractor={(row) => row.key}
          initialScrollIndex={initialIndex()}
          header={header}
          footer={footer}
          class="flex-1"
          testID="reader-list"
        >
          {(row) => <View>{renderRow(row(), ctx)}</View>}
        </List>
      </If>
      <If when={sheets.current().kind === "translations"}>
        <TranslationSheet current={primaryLane} onPick={pickTranslation} onClose={() => sheets.close()} />
      </If>
      <If when={tafsirVerse(sheets.current())}>
        {(verse) => <TafsirSheet verse={verse()} onClose={() => sheets.close()} />}
      </If>
      <If when={wordsVerse(sheets.current())}>
        {(verse) => <WordsSheet verse={verse()} onClose={() => sheets.close()} />}
      </If>
    </View>
  );
}

function tafsirVerse(sheet: ReturnType<ReturnType<typeof createSheetState>["current"]>) {
  if (sheet.kind !== "tafsir") return null;
  return sheet.verse;
}

function wordsVerse(sheet: ReturnType<ReturnType<typeof createSheetState>["current"]>) {
  if (sheet.kind !== "words") return null;
  return sheet.verse;
}
