import { browser } from "$app/env";

import { idbDelete, idbGet, idbPut, openIdb } from "#lib/workers/idb.js";

const META_DB = "easyquran-sw-meta";
const META_STORE = "meta";
const ACTIVE_PACK_KEY = "activePack";

export interface ActivePack {
  packId: string;
  entries: number;
  bytes: number;
  savedAt: number;
}

function openMeta(): Promise<IDBDatabase> {
  return openIdb(META_DB, META_STORE);
}

export async function getActivePack(): Promise<ActivePack | null> {
  if (!browser) return null;
  const value = await idbGet<ActivePack>(await openMeta(), META_STORE, ACTIVE_PACK_KEY);
  return value && typeof value.packId === "string" ? value : null;
}

export async function setActivePack(pack: ActivePack): Promise<void> {
  if (!browser) return;
  await idbPut(await openMeta(), META_STORE, pack, ACTIVE_PACK_KEY);
}

export async function clearActivePack(): Promise<void> {
  if (!browser) return;
  await idbDelete(await openMeta(), META_STORE, ACTIVE_PACK_KEY);
}
