import type { JSX } from "nsh";
import { cleanup, signal, Text, View } from "nsh";

import { AuthStore, ConnectivityStore, getSync, PlatformStore, SyncStore, tr } from "../../stores/app";
import { Button } from "../../ui";
import { bumpLibrary, loader, parseStatus, type SyncStatus, trf } from "./library";

const POLL_MS = 15000;

function statusLine(status: SyncStatus): string {
  if (!ConnectivityStore.online()) return tr("reader_bookmarks_offline", "Offline — changes sync when you're back online.");
  if (status.sessionLost) return tr("auth_session_expired_banner", "Session expired — sign in to resume sync");
  if (!status.signedIn) return tr("reader_bookmarks_local_only", "Saved on this device");
  if (status.phase === "syncing") return tr("reader_bookmarks_syncing", "Syncing…");
  if (status.lastError !== null) return tr("reader_bookmarks_sync_error", "Couldn't sync your bookmarks. Retrying automatically…");
  if (status.pending === 1) return tr("reader_bookmarks_pending_one", "1 change waiting to sync");
  if (status.pending > 1) return trf("reader_bookmarks_pending", "{count} changes waiting to sync", { count: status.pending });
  return tr("reader_bookmarks_synced", "Synced");
}

function problemLine(status: SyncStatus, rejectedKey: string, rejectedFallback: string, cappedKey: string, cappedFallback: string): string | null {
  if (status.rejected > 0) return trf(rejectedKey, rejectedFallback, { count: status.rejected });
  if (status.capped > 0) return trf(cappedKey, cappedFallback, { count: status.capped });
  return null;
}

export interface SyncStatusBarProps {
  domain: "bookmarks" | "sessions";
}

export function SyncStatusBar(props: SyncStatusBarProps): JSX.Element {
  const tick = signal(0);
  const busy = signal(false);
  const timer = setInterval(() => tick.update((n) => n + 1), POLL_MS);
  cleanup(() => clearInterval(timer));
  const status = loader(async () => {
    tick();
    return parseStatus(await getSync().status());
  }, parseStatus(null));
  const problem = (): string | null => {
    if (props.domain === "bookmarks") {
      return problemLine(
        status.value(),
        "reader_bookmarks_rows_rejected",
        "{count} bookmarks could not sync. They stay on this device.",
        "reader_bookmarks_rows_capped",
        "{count} bookmarks wait for room in your account. They stay on this device.",
      );
    }
    return problemLine(
      status.value(),
      "reader_threads_rows_rejected",
      "{count} reading positions could not sync. They stay on this device.",
      "reader_threads_rows_capped",
      "{count} reading positions wait for room in your account. They stay on this device.",
    );
  };
  const canFlush = (): boolean => SyncStore.ready() && AuthStore.signedIn() && ConnectivityStore.online() && !busy();
  const flush = async (): Promise<void> => {
    busy.set(true);
    try {
      await SyncStore.flush(props.domain);
    } catch (error) {
      PlatformStore.report(error);
    } finally {
      busy.set(false);
      bumpLibrary();
    }
  };
  return (
    <View class="gap-1 py-1" testID={`sync-status-${props.domain}`}>
      <View class="flex-row items-center justify-between gap-2">
        <Text class="flex-1 text-xs text-muted-foreground line-clamp-1">
          {statusLine(status.value())}
        </Text>
        <If when={canFlush()}>
          <Button size="sm" variant="ghost" onPress={() => void flush()}>
            {tr("native_sync_now", "Sync now")}
          </Button>
        </If>
      </View>
      <If when={problem()}>{(text) => <Text class="text-xs text-destructive">{text()}</Text>}</If>
    </View>
  );
}
