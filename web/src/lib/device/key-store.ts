import { idbDelete, idbGet, idbPut, openIdb } from "#lib/workers/idb.js";

import type { PublicJwk } from "./keys";

const DB_NAME = "easyquran-device";
const STORE = "keys";

export interface StoredDeviceKey {
  deviceId: string;
  privateKey: CryptoKey;
  publicJwk: PublicJwk;
}

export interface DeviceKeyStore {
  get(owner: string): Promise<StoredDeviceKey | undefined>;
  putIfAbsent(owner: string, record: StoredDeviceKey): Promise<StoredDeviceKey>;
  put(owner: string, record: StoredDeviceKey): Promise<void>;
}

export function idbKeyStore(): DeviceKeyStore {
  return {
    async get(owner) {
      return idbGet<StoredDeviceKey>(await openIdb(DB_NAME, STORE), STORE, owner);
    },
    async putIfAbsent(owner, record) {
      const db = await openIdb(DB_NAME, STORE);
      return new Promise<StoredDeviceKey>((resolve, reject) => {
        const tx = db.transaction(STORE, "readwrite");
        const store = tx.objectStore(STORE);
        let winner: StoredDeviceKey = record;
        const probe = store.get(owner);
        probe.onsuccess = () => {
          const existing: StoredDeviceKey | undefined = probe.result;
          if (existing === undefined) store.put(record, owner);
          else winner = existing;
        };
        tx.oncomplete = () => resolve(winner);
        tx.onerror = () => reject(tx.error);
        tx.onabort = () => reject(tx.error);
      });
    },
    async put(owner, record) {
      await idbPut(await openIdb(DB_NAME, STORE), STORE, record, owner);
    },
  };
}

export function memoryKeyStore(): DeviceKeyStore {
  const records = new Map<string, StoredDeviceKey>();
  return {
    get: (owner) => Promise.resolve(records.get(owner)),
    putIfAbsent: (owner, record) => {
      const existing = records.get(owner);
      if (existing !== undefined) return Promise.resolve(existing);
      records.set(owner, record);
      return Promise.resolve(record);
    },
    put: (owner, record) => {
      records.set(owner, record);
      return Promise.resolve();
    },
  };
}

export async function deleteDeviceKey(owner: string): Promise<void> {
  await idbDelete(await openIdb(DB_NAME, STORE), STORE, owner);
}

export async function generateDeviceKey(deviceId: string): Promise<StoredDeviceKey> {
  const pair = await crypto.subtle.generateKey({ name: "ECDSA", namedCurve: "P-256" }, false, ["sign", "verify"]);
  const jwk = await crypto.subtle.exportKey("jwk", pair.publicKey);
  if (jwk.x === undefined || jwk.y === undefined) throw new Error("device key export has no point");
  return {
    deviceId,
    privateKey: pair.privateKey,
    publicJwk: { kty: "EC", crv: "P-256", x: jwk.x, y: jwk.y },
  };
}

export async function ensureDeviceKey(
  store: DeviceKeyStore,
  owner: string,
  deviceId: string,
): Promise<StoredDeviceKey> {
  const existing = await store.get(owner);
  if (existing !== undefined && existing.deviceId === deviceId) return existing;
  const fresh = await generateDeviceKey(deviceId);
  if (existing === undefined) return store.putIfAbsent(owner, fresh);
  await store.put(owner, fresh);
  return fresh;
}

export async function repairDeviceKey(
  store: DeviceKeyStore,
  owner: string,
  key: StoredDeviceKey,
  deviceId: string,
): Promise<StoredDeviceKey> {
  const next: StoredDeviceKey = { ...key, deviceId };
  await store.put(owner, next);
  return next;
}
