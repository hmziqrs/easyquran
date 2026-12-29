import { idbGet, idbPut, openIdb } from "./idb";

export { openIdb };

export interface ByteStore {
  get(tag: string, key: string): Promise<Uint8Array<ArrayBuffer> | null>;
  put(tag: string, key: string, bytes: Uint8Array<ArrayBuffer>): Promise<boolean>;
}

export function hasOpfs(): boolean {
  return typeof navigator !== "undefined" && typeof navigator.storage?.getDirectory === "function";
}

export function createIdbStore(dbName: string, storeName: string): ByteStore {
  const idbKey = (tag: string, key: string): string => `${tag}:${key}`;
  return {
    async get(tag, key) {
      try {
        const db = await openIdb(dbName, storeName);
        const buf = await idbGet<ArrayBuffer>(db, storeName, idbKey(tag, key));
        return buf instanceof ArrayBuffer ? new Uint8Array(buf) : null;
      } catch {
        return null;
      }
    },
    async put(tag, key, bytes) {
      try {
        const db = await openIdb(dbName, storeName);
        await idbPut(db, storeName, bytes.buffer, idbKey(tag, key));
        return true;
      } catch {
        return false;
      }
    },
  };
}
