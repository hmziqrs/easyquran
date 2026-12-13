import { AlertDialog } from "nsh/base";
import { computed, effect, List, signal, Text, View } from "nsh";
import { Progress } from "shadcn-nsh/progress";
import { NativeIconButton, PlatformButton, PlatformSegmented } from "../../ui";
import { QuranStore, tr } from "../../stores/app";
import { formatBytes, trArgs } from "../reader/data";
import {
  arabicItems,
  download,
  DownloadsStore,
  prune,
  refresh,
  remove,
  translationItems,
  type DownloadItem,
  type Progress as LoadProgress,
} from "./store";

type Filter = "device" | "all";
const FILTERS: readonly Filter[] = ["device", "all"];
const ROW_HEIGHT = 76;

type Entry = { kind: "section"; key: string; title: string } | { kind: "item"; key: string; item: DownloadItem };

function percent(value: LoadProgress): number {
  if (value.total <= 0) return 0;
  return Math.min(100, Math.round((value.loaded / value.total) * 100));
}

async function confirmRemove(item: DownloadItem): Promise<void> {
  const result = await AlertDialog.show({
    title: tr("settings_storage_remove_confirm_title", "Remove download?"),
    description: item.name,
    actions: [
      { id: "cancel", label: tr("settings_storage_remove_cancel", "Cancel"), role: "cancel" },
      { id: "remove", label: tr("settings_storage_remove_confirm_action", "Remove"), role: "destructive" },
    ],
  });
  if (result.action === "remove") await remove(item);
}

function stateLabel(item: DownloadItem, installed: ReadonlySet<string>): string {
  const running = DownloadsStore.progress().get(item.id);
  if (running !== undefined) return trArgs("downloads_progress", "{percent}%", { percent: percent(running) });
  if (DownloadsStore.failed().has(item.id)) return tr("settings_storage_pack_status_error", "Failed");
  if (item.bundled) return tr("native_downloads_included", "Included");
  if (installed.has(item.id)) return tr("downloads_state_ready", "On device");
  return tr("downloads_state_missing", "Not downloaded");
}

function ItemRow(props: { item: DownloadItem; installed: ReadonlySet<string> }) {
  const running = (): LoadProgress | undefined => DownloadsStore.progress().get(props.item.id);
  const onDevice = (): boolean => props.installed.has(props.item.id);
  const bytes = (): number => DownloadsStore.usage().byId.get(props.item.id) ?? props.item.sizeBytes;
  return (
    <View class="justify-center gap-1 border-b border-border px-4" style={{ height: ROW_HEIGHT }} testID={`download-${props.item.id}`}>
      <View class="flex-row items-center gap-2">
        <View class="flex-1">
          <Text class="text-base text-foreground">
            {props.item.name}
          </Text>
          <Text class="text-xs text-muted-foreground">
            {`${stateLabel(props.item, props.installed)} · ${formatBytes(bytes())}`}
          </Text>
        </View>
        <If when={!onDevice() && running() === undefined}>
          <NativeIconButton
            symbol="arrow.down.circle"
            label={tr("reader_share_download", "Download")}
            testID={`download-get-${props.item.id}`}
            onPress={() => void download(props.item)}
          />
        </If>
        <If when={onDevice() && !props.item.bundled}>
          <NativeIconButton
            symbol="trash"
            label={tr("settings_storage_remove", "Remove")}
            testID={`download-remove-${props.item.id}`}
            onPress={() => void confirmRemove(props.item)}
          />
        </If>
      </View>
      <If when={running()}>{(value) => <Progress value={percent(value())} height={3} />}</If>
    </View>
  );
}

function SectionRow(props: { title: string }) {
  return (
    <View class="px-4 pb-2 pt-5">
      <Text class="text-xs font-semibold uppercase tracking-wide text-muted-foreground">{props.title}</Text>
    </View>
  );
}

export function DownloadsScreen() {
  const filter = signal<Filter>("device");
  const arabic = arabicItems();
  const translations = translationItems();
  effect(() => {
    void refresh();
  });
  const installed = computed<ReadonlySet<string>>(() => new Set(QuranStore.installed()));
  const entries = computed<Entry[]>(() => {
    const all = filter() === "all";
    const keep = (item: DownloadItem): boolean => all || item.bundled || installed().has(item.id) || DownloadsStore.progress().has(item.id);
    const out: Entry[] = [{ kind: "section", key: "s:arabic", title: tr("downloads_quran_heading", "Qur'an text") }];
    for (const item of arabic) out.push({ kind: "item", key: item.id, item });
    out.push({ kind: "section", key: "s:translations", title: tr("downloads_translations_heading", "Translations") });
    for (const item of translations) {
      if (keep(item)) out.push({ kind: "item", key: item.id, item });
    }
    return out;
  });
  const header = (
    <View class="gap-4 px-4 pb-2 pt-4">
      <Text class="text-sm text-muted-foreground">{tr("downloads_intro", "Text you download reads without a connection.")}</Text>
      <View class="gap-1 rounded-xl border border-border bg-card px-4 py-3.5" testID="downloads-usage">
        <Text class="text-xs font-semibold uppercase tracking-wide text-muted-foreground">{tr("settings_section_storage", "Storage")}</Text>
        <Text class="text-base font-medium text-foreground" testID="downloads-usage-total">
          {trArgs("settings_storage_used_of", "{used} used", { used: formatBytes(DownloadsStore.usage().totalBytes) })}
        </Text>
      </View>
      <PlatformSegmented
        class="w-full"
        items={[tr("downloads_state_ready", "On device"), tr("downloads_translations_heading", "All")]}
        selected={FILTERS.indexOf(filter())}
        label={tr("downloads_title", "Downloads")}
        testID="downloads-filter"
        onChange={(index) => filter.set(FILTERS[index] ?? "device")}
      />
      <If when={DownloadsStore.notice()}>
        {(message) => (
          <View class="flex-row items-center gap-2 rounded-lg bg-muted px-3 py-2" testID="downloads-notice">
            <Text class="flex-1 text-sm text-foreground">{message()}</Text>
            <NativeIconButton symbol="xmark" label={tr("reader_dismiss_notification", "Dismiss")} onPress={() => DownloadsStore.dismissNotice()} />
          </View>
        )}
      </If>
    </View>
  );
  const footer = (
    <View class="px-4 pb-24 pt-4">
      <PlatformButton
        variant="gray"
        symbol="trash"
        title={tr("native_downloads_prune", "Remove unused downloads")}
        testID="downloads-prune"
        onPress={() => void prune()}
      />
    </View>
  );
  return (
    <View class="flex-1 bg-background" testID="downloads-screen">
      <List
        each={entries()}
        keyExtractor={(entry) => entry.key}
        estimatedItemSize={ROW_HEIGHT}
        header={header}
        footer={footer}
        class="flex-1"
        testID="downloads-list"
      >
        {(entry) => <View>{renderEntry(entry(), installed())}</View>}
      </List>
    </View>
  );
}

function renderEntry(entry: Entry, installed: ReadonlySet<string>) {
  if (entry.kind === "section") return <SectionRow title={entry.title} />;
  return <ItemRow item={entry.item} installed={installed} />;
}
