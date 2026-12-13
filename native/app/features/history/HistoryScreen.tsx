import type { JSX } from "nsh";
import { computed, List, Text, View } from "nsh";

import { activeTabHidesBar, isDesktopLayout, openRoute } from "../../shell/router";
import { getSync, tr } from "../../stores/app";
import { Badge, Button, NativeActionMenu, tabBarBottomInset, toast, type ActionMenuChoice } from "../../ui";
import {
  attempt,
  confirmAction,
  loader,
  offerUndo,
  parseReadingMark,
  parseThread,
  parseThreads,
  type ReadingMark,
  reference,
  shortDate,
  surahAyahCount,
  surahName,
  type Thread,
  trf,
  versePath,
} from "../bookmarks/library";
import { SyncStatusBar } from "../bookmarks/SyncStatus";

const ROW_HEIGHT = 72;

type Item = { kind: "heading"; id: string; title: string } | { kind: "thread"; id: string; thread: Thread; archived: boolean };

interface Snapshot {
  open: Thread[];
  archive: Thread[];
  offer: string | null;
  mark: ReadingMark | null;
}

const EMPTY: Snapshot = { open: [], archive: [], offer: null, mark: null };

async function readSnapshot(): Promise<Snapshot> {
  const sync = getSync();
  const [open, archive, offer, mark] = await Promise.all([sync.threads(true), sync.history(), sync.resumeOffer(), sync.readingBookmark()]);
  return { open: parseThreads(open), archive: parseThreads(archive), offer, mark: parseReadingMark(mark) };
}

export function buildItems(snapshot: Snapshot): Item[] {
  const items: Item[] = [];
  if (snapshot.open.length > 0) {
    items.push({ kind: "heading", id: "h-open", title: tr("reader_threads_title", "Continue reading") });
    for (const thread of snapshot.open) items.push({ kind: "thread", id: thread.id, thread, archived: false });
  }
  if (snapshot.archive.length > 0) {
    items.push({ kind: "heading", id: "h-archive", title: tr("reader_threads_history", "History") });
    for (const thread of snapshot.archive) items.push({ kind: "thread", id: `a-${thread.id}`, thread, archived: true });
  }
  return items;
}

function deviceLabel(thread: Thread): string {
  if (thread.deviceName !== null && thread.deviceName !== "") return trf("reader_threads_on_device", "on {name}", { name: thread.deviceName });
  if (thread.device === "phone") return tr("reader_threads_on_phone", "on your phone");
  if (thread.device === "tablet") return tr("reader_threads_on_tablet", "on your tablet");
  return tr("reader_threads_on_desktop", "on your computer");
}

function threadDetail(thread: Thread): string {
  const total = surahAyahCount(thread.surah);
  const parts = [deviceLabel(thread)];
  if (total > 0) parts.unshift(trf("reader_threads_verse_of", "Verse {ayah} of {total}", { ayah: thread.ayah, total }));
  const date = shortDate(thread.updatedAt);
  if (date !== "") parts.push(date);
  return parts.join(" · ");
}

function statusLabel(thread: Thread): string {
  if (thread.endReason === "completed") return tr("reader_threads_completed", "Finished");
  return tr("reader_threads_paused", "Paused");
}

function openThread(thread: Thread): void {
  openRoute(versePath(thread.surah, thread.ayah, thread.sourceId));
}

async function startOver(): Promise<void> {
  let next: Thread | null = null;
  const ok = await attempt(async () => {
    next = parseThread(await getSync().startOver());
  });
  if (!ok) return;
  const thread: Thread | null = next;
  if (thread !== null) openThread(thread);
}

async function clearHistory(): Promise<void> {
  const sure = await confirmAction(tr("reader_threads_clear_all", "Clear all"), null, tr("reader_threads_clear_all", "Clear all"));
  if (!sure) return;
  let cleared = 0;
  const ok = await attempt(async () => {
    cleared = await getSync().clearHistory();
  });
  if (!ok) {
    toast.error(tr("reader_threads_clear_failed", "Couldn't load all of your history, so nothing was cleared. Try again."));
    return;
  }
  if (cleared === 0) return;
  offerUndo(tr("reader_threads_cleared", "History cleared."), () => getSync().undoClearHistory());
}

async function clearReadingMark(): Promise<void> {
  const ok = await attempt(() => getSync().clearReadingBookmark());
  if (!ok) return;
  offerUndo(tr("reader_bookmarks_removed", "Bookmark removed."), () => getSync().undoReadingBookmark());
}

function onThreadChoice(thread: Thread, archived: boolean, choice: ActionMenuChoice): void {
  if (choice.index === 0) {
    openThread(thread);
    return;
  }
  if (choice.index !== 1) return;
  if (archived) {
    void attempt(() => getSync().removeThread(thread.id));
    return;
  }
  void attempt(() => getSync().dismissThread(thread.id));
}

function threadTag(archived: boolean): string {
  if (archived) return "past";
  return "open";
}

function ThreadRow(props: { thread: Thread; archived: boolean }): JSX.Element {
  const secondLabel = (): string => {
    if (props.archived) return tr("reader_threads_delete", "Delete from history");
    return tr("reader_threads_dismiss", "Remove from Continue");
  };
  return (
    <View class="flex-row items-center gap-3 border-b border-border px-4" style={{ height: ROW_HEIGHT }} role="button" onPress={() => openThread(props.thread)}>
      <View class="flex-1 gap-0.5">
        <Text class="text-base font-medium text-foreground line-clamp-1">{reference(props.thread.surah, props.thread.ayah)}</Text>
        <Text class="text-xs text-muted-foreground line-clamp-1">{threadDetail(props.thread)}</Text>
      </View>
      <If when={props.archived}>
        <Badge variant="outline">{statusLabel(props.thread)}</Badge>
      </If>
      <NativeActionMenu
        label={tr("native_menu_more", "More")}
        items={[{ title: tr("reader_reading_bookmark_open", "Open") }, { title: secondLabel(), destructive: true }]}
        testID={`thread-menu-${threadTag(props.archived)}-${props.thread.surah}-${props.thread.ayah}`}
        onSelect={(choice) => onThreadChoice(props.thread, props.archived, choice)}
      />
    </View>
  );
}

function HistoryRow(props: { item: () => Item }): JSX.Element {
  const item = (): Item => props.item();
  const heading = (): string | null => {
    const current = item();
    if (current.kind === "heading") return current.title;
    return null;
  };
  const thread = (): { thread: Thread; archived: boolean } | null => {
    const current = item();
    if (current.kind === "thread") return { thread: current.thread, archived: current.archived };
    return null;
  };
  return (
    <View>
      <If when={heading()}>
        {(title) => (
          <View class="justify-end px-4 pb-1" style={{ height: ROW_HEIGHT }}>
            <Text class="text-sm font-semibold text-muted-foreground">{title()}</Text>
          </View>
        )}
      </If>
      <If when={thread()}>{(entry) => <ThreadRow thread={entry().thread} archived={entry().archived} />}</If>
    </View>
  );
}

function ResumeCard(props: { offer: string; thread: Thread | null }): JSX.Element {
  const title = (): string => {
    const thread = props.thread;
    if (thread === null) return tr("reader_threads_title", "Continue reading");
    return trf("reader_continue_reading", "Continue reading — {reference}", { reference: reference(thread.surah, thread.ayah) });
  };
  return (
    <View class="gap-2 rounded-lg border border-border bg-card p-3" testID="resume-offer">
      <Text class="text-sm font-semibold text-foreground">{title()}</Text>
      <View class="flex-row flex-wrap gap-2">
        <Button size="sm" onPress={() => openRoute(props.offer)} testID="resume-open">
          {tr("reader_reading_bookmark_open", "Open")}
        </Button>
        <Button size="sm" variant="outline" onPress={() => void startOver()} testID="resume-start-over">
          {tr("reader_threads_start_over", "Start over")}
        </Button>
        <Button size="sm" variant="ghost" onPress={() => void attempt(() => getSync().dismissOffer())} testID="resume-dismiss">
          {tr("reader_threads_close", "Close")}
        </Button>
      </View>
    </View>
  );
}

function ReadingMarkCard(props: { mark: ReadingMark }): JSX.Element {
  const detail = (): string =>
    trf("reader_reading_bookmark_detail", "{surah} · verse {ayah}", { surah: surahName(props.mark.surah), ayah: props.mark.ayah });
  return (
    <View class="flex-row items-center gap-3 rounded-lg border border-border bg-card p-3" testID="reading-mark">
      <View class="flex-1 gap-0.5">
        <Text class="text-sm font-semibold text-foreground">{tr("reader_reading_bookmark_title", "Your reading place")}</Text>
        <Text class="text-xs text-muted-foreground line-clamp-1">{detail()}</Text>
      </View>
      <Button size="sm" onPress={() => openRoute(versePath(props.mark.surah, props.mark.ayah, props.mark.sourceId))}>
        {tr("reader_reading_bookmark_open", "Open")}
      </Button>
      <NativeActionMenu
        label={tr("native_menu_more", "More")}
        items={[{ title: tr("reader_bookmarks_remove", "Remove"), destructive: true }]}
        testID="reading-mark-menu"
        onSelect={() => void clearReadingMark()}
      />
    </View>
  );
}

export function HistoryScreen(): JSX.Element {
  const data = loader(readSnapshot, EMPTY);
  const items = computed(() => buildItems(data.value()));
  const offerThread = computed((): Thread | null => data.value().open[0] ?? null);
  const emptyText = (): string => {
    if (data.loading()) return tr("reader_bookmarks_loading", "Loading your bookmarks…");
    return tr("reader_threads_empty", "Open any surah and start reading — it will wait for you here.");
  };
  const header = (
    <View class="gap-3 px-4 pb-2 pt-3">
      <If when={data.value().offer}>{(offer) => <ResumeCard offer={offer()} thread={offerThread()} />}</If>
      <If when={data.value().mark}>{(mark) => <ReadingMarkCard mark={mark()} />}</If>
      <View class="flex-row items-center justify-between gap-2">
        <Text class="flex-1 text-xs text-muted-foreground">{tr("reader_threads_history_empty", "Finished and paused readings show up here.")}</Text>
        <If when={data.value().archive.length > 0}>
          <Button size="sm" variant="ghost" onPress={() => void clearHistory()} testID="history-clear">
            {tr("reader_threads_clear_all", "Clear all")}
          </Button>
        </If>
      </View>
      <SyncStatusBar domain="sessions" />
    </View>
  );
  return (
    <View class="flex-1 bg-background">
      <List
        class="flex-1"
        each={items()}
        keyExtractor={(item) => item.id}
        estimatedItemSize={ROW_HEIGHT}
        header={header}
        footer={<View style={{ height: tabBarBottomInset(activeTabHidesBar(), isDesktopLayout()) }} />}
        empty={<Text class="px-6 py-10 text-center text-sm text-muted-foreground">{emptyText()}</Text>}
        testID="history-list"
      >
        {(item) => <HistoryRow item={item} />}
      </List>
    </View>
  );
}
