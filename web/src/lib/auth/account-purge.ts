import { deleteDeviceKey } from "#lib/device/key-store.js";
import { removeJSON } from "#lib/storage/safe-storage.js";
import { destroyAllSyncRecords } from "#lib/sync/outbox.js";

export const ACCOUNT_KEY_PREFIXES: readonly string[] = [
  "easyquran.preferences.",
  "easyquran.goals.",
  "easyquran.notes.",
  "easyquran.sessions.",
  "easyquran.bookmarks.user.",
  "easyquran.bookmarks.last-folder.",
  "easyquran.sync.clock.",
  "easyquran.device.registered.",
  "easyquran.device.id.",
  "easyquran.analytics.queue.",
];

export async function purgeAccountLocalData(userId: number): Promise<void> {
  const owner = String(userId);
  try {
    await destroyAllSyncRecords();
  } catch {}
  try {
    await deleteDeviceKey(owner);
  } catch {}
  for (const prefix of ACCOUNT_KEY_PREFIXES) {
    removeJSON(`${prefix}${owner}`);
  }
}
