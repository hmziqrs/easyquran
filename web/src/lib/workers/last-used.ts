import { idbDelete, idbPut, openIdb } from "./idb";
import { idbError } from "./idb-error";

export const META_DB = "easyquran-meta";
export const META_STORE = "lastUsed";

export async function stampLastUsed(id: string, when: number = Date.now()): Promise<void> {
  try {
    await idbPut(await openIdb(META_DB, META_STORE), META_STORE, when, id);
  } catch {}
}

export async function clearLastUsed(id: string): Promise<void> {
  try {
    await idbDelete(await openIdb(META_DB, META_STORE), META_STORE, id);
  } catch {}
}

export async function readLastUsedMap(): Promise<Map<string, number>> {
  const out = new Map<string, number>();
  const db = await openIdb(META_DB, META_STORE);
  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction(META_STORE, "readonly");
    const req = tx.objectStore(META_STORE).openCursor();
    req.onsuccess = () => {
      const cur = req.result;
      if (!cur) return;
      if (typeof cur.key === "string" && typeof cur.value === "number") {
        out.set(cur.key, cur.value);
      }
      cur.continue();
    };
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(idbError(tx.error, "transaction"));
    tx.onabort = () => reject(idbError(tx.error, "transaction"));
  });
  return out;
}
