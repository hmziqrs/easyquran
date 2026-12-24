import { browser } from "$app/env";

import { asNumber, asObject, asString } from "#lib/storage/index.js";
import { idbError } from "#lib/workers/idb-error.js";
import { runTxVoid } from "#lib/workers/idb.js";

import type { SyncMutation } from "./types";

const SYNC_DB = "easyquran-sync";
const OUTBOX_STORE = "outbox";
const DEAD_STORE = "dead";
const BY_DOMAIN_INDEX = "by_domain";
const SYNC_DB_VERSION = 3;

function newMutationId(): string {
  // why: crypto.randomUUID is missing on insecure origins (LAN http dev).
  if ("randomUUID" in crypto) return crypto.randomUUID();
  return `sync-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 12)}`;
}

export type SyncMutationDraft<P = unknown> = Omit<SyncMutation<P>, "seq">;

function decodeMutation(raw: unknown, seq: number): SyncMutation | null {
  const obj = asObject(raw);
  if (!obj) return null;
  const id = asString(obj.id);
  const domain = asString(obj.domain);
  const queuedAt = asNumber(obj.queuedAt, 0, Number.POSITIVE_INFINITY);
  if (id === undefined || domain === undefined || queuedAt === undefined) {
    return null;
  }
  return { id, domain, seq, payload: obj.payload, queuedAt };
}

function compareMutations(a: SyncMutation, b: SyncMutation): number {
  return a.seq - b.seq;
}

export interface QueueStorage {
  readonly kind: "idb" | "memory";
  readonly degraded?: boolean;
  read(domain: string, limit: number): Promise<SyncMutation[]>;
  readAll(): Promise<SyncMutation[]>;
  write<P>(record: SyncMutationDraft<P>): Promise<SyncMutation<P>>;
  erase(seqs: number[]): Promise<void>;
  clear(domain: string): Promise<number>;
  deadWrite<P>(record: SyncMutationDraft<P>): Promise<void>;
  reassign(from: string, to: string): Promise<number>;
}

export function memoryQueueStorage(): QueueStorage {
  const rows = new Map<number, SyncMutation>();
  const deadRows = new Map<number, SyncMutation>();
  let nextKey = 1;
  const readInto = (domain: string | null, limit: number): SyncMutation[] => {
    const matched: SyncMutation[] = [];
    for (const mutation of rows.values()) {
      if (domain === null || mutation.domain === domain) matched.push(mutation);
    }
    matched.sort(compareMutations);
    return matched.slice(0, limit);
  };
  return {
    kind: "memory",
    read: (domain, limit) => Promise.resolve(readInto(domain, limit)),
    readAll: () => Promise.resolve(readInto(null, Number.POSITIVE_INFINITY)),
    write<P>(record: SyncMutationDraft<P>) {
      const stored: SyncMutation<P> = { ...record, seq: nextKey };
      rows.set(nextKey, stored);
      nextKey += 1;
      return Promise.resolve(stored);
    },
    erase(seqs) {
      for (const seq of seqs) rows.delete(seq);
      return Promise.resolve();
    },
    clear(domain) {
      const seqs = [...rows.values()].filter((m) => m.domain === domain).map((m) => m.seq);
      for (const seq of seqs) rows.delete(seq);
      return Promise.resolve(seqs.length);
    },
    deadWrite<P>(record: SyncMutationDraft<P>) {
      const dead: SyncMutation<P> = { ...record, seq: nextKey };
      deadRows.set(nextKey, dead);
      nextKey += 1;
      return Promise.resolve();
    },
    reassign(from, to) {
      if (from === to) return Promise.resolve(0);
      const matched = readInto(from, Number.POSITIVE_INFINITY);
      for (const mutation of matched) {
        const stored: SyncMutation = {
          id: mutation.id,
          domain: to,
          seq: nextKey,
          payload: mutation.payload,
          queuedAt: mutation.queuedAt,
        };
        rows.set(nextKey, stored);
        nextKey += 1;
        rows.delete(mutation.seq);
      }
      return Promise.resolve(matched.length);
    },
  };
}

function readRange(db: IDBDatabase, storeName: string, domain: string | null, limit: number): Promise<SyncMutation[]> {
  return new Promise<SyncMutation[]>((resolve, reject) => {
    const out: SyncMutation[] = [];
    const corrupt: number[] = [];
    const tx = db.transaction(storeName, "readonly");
    const store = tx.objectStore(storeName);
    const request =
      domain === null ? store.openCursor() : store.index(BY_DOMAIN_INDEX).openCursor(IDBKeyRange.only(domain));
    request.onsuccess = () => {
      const cursor = request.result;
      if (cursor === null || out.length >= limit) {
        resolve(out);
        if (corrupt.length > 0) {
          void runTxVoid(db, storeName, "readwrite", (purge) => {
            for (const seq of corrupt) purge.delete(seq);
          }).catch(() => undefined);
        }
        return;
      }
      const seq = asNumber(cursor.primaryKey, 1, Number.MAX_SAFE_INTEGER);
      const decoded = seq === undefined ? null : decodeMutation(cursor.value, seq);
      if (decoded !== null) out.push(decoded);
      else if (seq !== undefined) corrupt.push(seq);
      cursor.continue();
    };
    request.onerror = () => reject(idbError(request.error, "outbox cursor"));
  });
}

function putAutoKey<P>(db: IDBDatabase, storeName: string, record: SyncMutationDraft<P>): Promise<SyncMutation<P>> {
  return new Promise<SyncMutation<P>>((resolve, reject) => {
    const tx = db.transaction(storeName, "readwrite");
    const request = tx.objectStore(storeName).put(record);
    request.onsuccess = () => {
      const seq = asNumber(request.result, 1, Number.MAX_SAFE_INTEGER);
      if (seq === undefined) {
        reject(
          idbError(new DOMException("outbox key generator returned a non-integer key", "DataError"), "outbox put"),
        );
        return;
      }
      resolve({ ...record, seq });
    };
    tx.onerror = () => reject(idbError(tx.error, "outbox put"));
    tx.onabort = () => reject(idbError(tx.error, "outbox put abort"));
  });
}

function reassignInStore(db: IDBDatabase, from: string, to: string): Promise<number> {
  return new Promise<number>((resolve, reject) => {
    let moved = 0;
    const tx = db.transaction(OUTBOX_STORE, "readwrite");
    const store = tx.objectStore(OUTBOX_STORE);
    const request = store.index(BY_DOMAIN_INDEX).openCursor(IDBKeyRange.only(from));
    request.onsuccess = () => {
      const cursor = request.result;
      if (cursor === null) return;
      const seq = asNumber(cursor.primaryKey, 1, Number.MAX_SAFE_INTEGER);
      const decoded = seq === undefined ? null : decodeMutation(cursor.value, seq);
      if (decoded !== null) {
        store.put({
          id: decoded.id,
          domain: to,
          payload: decoded.payload,
          queuedAt: decoded.queuedAt,
        });
        cursor.delete();
        moved += 1;
      } else if (seq !== undefined) {
        cursor.delete();
      }
      cursor.continue();
    };
    tx.oncomplete = () => resolve(moved);
    tx.onerror = () => reject(idbError(tx.error, "outbox reassign"));
    tx.onabort = () => reject(idbError(tx.error, "outbox reassign abort"));
  });
}

function hasDomainIndex(store: IDBObjectStore): boolean {
  return Array.from(store.indexNames).includes(BY_DOMAIN_INDEX);
}

function ensureOutboxStore(upgrading: IDBDatabase, upgradeTx: IDBTransaction | null): void {
  if (upgradeTx === null) throw new Error("sync upgrade without a versionchange transaction");
  if (upgrading.objectStoreNames.contains(OUTBOX_STORE)) {
    const store = upgradeTx.objectStore(OUTBOX_STORE);
    if (!hasDomainIndex(store)) store.createIndex(BY_DOMAIN_INDEX, "domain");
    return;
  }
  const store = upgrading.createObjectStore(OUTBOX_STORE, { autoIncrement: true });
  store.createIndex(BY_DOMAIN_INDEX, "domain");
}

export function idbQueueStorage(): QueueStorage {
  let connection: Promise<IDBDatabase> | null = null;
  const db = (): Promise<IDBDatabase> => {
    connection ??= new Promise<IDBDatabase>((resolve, reject) => {
      const req = indexedDB.open(SYNC_DB, SYNC_DB_VERSION);
      req.onupgradeneeded = () => {
        ensureOutboxStore(req.result, req.transaction);
        if (!req.result.objectStoreNames.contains(DEAD_STORE)) {
          const dead = req.result.createObjectStore(DEAD_STORE, { autoIncrement: true });
          dead.createIndex(BY_DOMAIN_INDEX, "domain");
        }
      };
      req.onsuccess = () => {
        const opened = req.result;
        opened.onclose = () => {
          connection = null;
        };
        opened.onversionchange = () => {
          opened.close();
          connection = null;
        };
        resolve(opened);
      };
      req.onerror = () => reject(idbError(req.error, "sync open"));
    });
    void connection.catch(() => {
      connection = null;
    });
    return connection;
  };
  return {
    kind: "idb",
    async read(domain, limit) {
      return readRange(await db(), OUTBOX_STORE, domain, limit);
    },
    async readAll() {
      return readRange(await db(), OUTBOX_STORE, null, Number.POSITIVE_INFINITY);
    },
    async write<P>(record: SyncMutationDraft<P>) {
      return putAutoKey(await db(), OUTBOX_STORE, record);
    },
    async deadWrite<P>(record: SyncMutationDraft<P>) {
      await putAutoKey(await db(), DEAD_STORE, record);
    },
    async erase(seqs) {
      if (seqs.length === 0) return;
      await runTxVoid(await db(), OUTBOX_STORE, "readwrite", (store) => {
        for (const seq of seqs) store.delete(seq);
      });
    },
    async clear(domain) {
      const opened = await db();
      return new Promise<number>((resolve, reject) => {
        let removed = 0;
        const tx = opened.transaction(OUTBOX_STORE, "readwrite");
        const request = tx.objectStore(OUTBOX_STORE).index(BY_DOMAIN_INDEX).openCursor(IDBKeyRange.only(domain));
        request.onsuccess = () => {
          const cursor = request.result;
          if (cursor === null) return;
          cursor.delete();
          removed += 1;
          cursor.continue();
        };
        tx.oncomplete = () => resolve(removed);
        tx.onerror = () => reject(idbError(tx.error, "outbox clear"));
        tx.onabort = () => reject(idbError(tx.error, "outbox clear abort"));
      });
    },
    async reassign(from, to) {
      if (from === to) return 0;
      return reassignInStore(await db(), from, to);
    },
  };
}

export function resilientQueueStorage(
  primary: QueueStorage,
  fallback: () => QueueStorage = memoryQueueStorage,
): QueueStorage {
  let memory: QueueStorage | null = null;
  const attempt = async <T>(op: (storage: QueueStorage) => Promise<T>): Promise<T> => {
    if (memory !== null) return op(memory);
    try {
      return await op(primary);
    } catch {
      memory = fallback();
      return op(memory);
    }
  };
  return {
    get kind() {
      return (memory ?? primary).kind;
    },
    get degraded() {
      return memory !== null;
    },
    read: (domain, limit) => attempt((storage) => storage.read(domain, limit)),
    readAll: () => attempt((storage) => storage.readAll()),
    write: <P>(record: SyncMutationDraft<P>) => attempt((storage) => storage.write(record)),
    deadWrite: <P>(record: SyncMutationDraft<P>) => attempt((storage) => storage.deadWrite(record)),
    erase: (seqs) => attempt((storage) => storage.erase(seqs)),
    clear: (domain) => attempt((storage) => storage.clear(domain)),
    reassign: (from, to) => attempt((storage) => storage.reassign(from, to)),
  };
}

function openExistingSyncDb(): Promise<IDBDatabase | null> {
  return new Promise<IDBDatabase | null>((resolve) => {
    const req = indexedDB.open(SYNC_DB, SYNC_DB_VERSION);
    req.onupgradeneeded = () => {
      req.transaction?.abort();
    };
    req.onsuccess = () => {
      const opened = req.result;
      if (opened.objectStoreNames.contains(OUTBOX_STORE) && opened.objectStoreNames.contains(DEAD_STORE)) {
        resolve(opened);
        return;
      }
      opened.close();
      resolve(null);
    };
    req.onerror = () => resolve(null);
  });
}

export async function destroyAllSyncRecords(): Promise<void> {
  if (!browser || !("indexedDB" in globalThis)) return;
  const opened = await openExistingSyncDb();
  if (opened === null) return;
  try {
    await new Promise<void>((resolve, reject) => {
      const tx = opened.transaction([OUTBOX_STORE, DEAD_STORE], "readwrite");
      tx.objectStore(OUTBOX_STORE).clear();
      tx.objectStore(DEAD_STORE).clear();
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(idbError(tx.error, "sync destroy"));
      tx.onabort = () => reject(idbError(tx.error, "sync destroy abort"));
    });
  } finally {
    opened.close();
  }
}

function defaultQueueStorage(): QueueStorage {
  if (browser && "indexedDB" in globalThis) return resilientQueueStorage(idbQueueStorage());
  return memoryQueueStorage();
}

export class Outbox {
  readonly storage: QueueStorage;
  #chain: Promise<unknown> = Promise.resolve();

  constructor(storage: QueueStorage) {
    this.storage = storage;
  }

  get degraded(): boolean {
    return this.storage.degraded === true;
  }

  #serialized<T>(op: () => Promise<T>): Promise<T> {
    const run = this.#chain.then(op, op);
    this.#chain = run.then(
      () => undefined,
      () => undefined,
    );
    return run;
  }

  enqueue<P>(domain: string, payload: P): Promise<SyncMutation<P>> {
    return this.#serialized(() => this.storage.write({ id: newMutationId(), domain, payload, queuedAt: Date.now() }));
  }

  take(domain: string, limit: number): Promise<SyncMutation[]> {
    return this.#serialized(() => this.storage.read(domain, limit));
  }

  async remove(domain: string, ids: string[]): Promise<void> {
    if (ids.length === 0) return;
    await this.#serialized(async () => {
      const idSet = new Set(ids);
      const queued = await this.storage.read(domain, Number.POSITIVE_INFINITY);
      const seqs = queued.filter((mutation) => idSet.has(mutation.id)).map((m) => m.seq);
      if (seqs.length > 0) await this.storage.erase(seqs);
    });
  }

  clear(domain: string): Promise<number> {
    return this.#serialized(() => this.storage.clear(domain));
  }

  async deadLetter<P>(domain: string, mutation: SyncMutation<P>): Promise<void> {
    await this.#serialized(async () => {
      await this.storage.deadWrite({
        id: mutation.id,
        domain,
        payload: mutation.payload,
        queuedAt: mutation.queuedAt,
      });
      await this.storage.erase([mutation.seq]);
    });
  }

  reassign(from: string, to: string): Promise<number> {
    return this.#serialized(() => this.storage.reassign(from, to));
  }

  count(domain: string): Promise<number> {
    return this.#serialized(async () => (await this.storage.read(domain, Number.POSITIVE_INFINITY)).length);
  }

  all(): Promise<SyncMutation[]> {
    return this.#serialized(() => this.storage.readAll());
  }
}

export function createOutbox(storage?: QueueStorage): Outbox {
  return new Outbox(storage ?? defaultQueueStorage());
}
