import { ACCOUNT_KEY_PREFIXES } from "#lib/auth/account-traces.js";
import { deleteDeviceKey } from "#lib/device/key-store.js";
import { removeJSON } from "#lib/storage/safe-storage.js";
import { destroyAllSyncRecords } from "#lib/sync/outbox.js";

export { ACCOUNT_KEY_PREFIXES };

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
