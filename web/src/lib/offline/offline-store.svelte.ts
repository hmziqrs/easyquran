import { browser } from "$app/env";
import { compact, uniq } from "es-toolkit";

import { clearActivePack, getActivePack, setActivePack } from "#lib/offline/meta.js";
import { decodePack } from "#lib/offline/pack.js";
import { readJSON, writeJSON } from "#lib/storage/index.js";

const MIRROR_KEY = "easyquran.offline.pack";

const MANIFEST_FETCH: RequestInit = { cache: "no-cache" };
const PACK_LOCK = "easyquran.offline.pack";

export type OfflineStatus = "idle" | "downloading" | "staging" | "active" | "error" | "unavailable";

interface PackMirror {
  packId: string;
  entries: number;
  bytes: number;
  savedAt: number;
}

interface OfflineManifest {
  pack: string;
  bytes: number;
  entries: number;
  appVersion?: string;
}

type PackState = "unknown" | "intact" | "incomplete";

function packCacheName(packId: string): string {
  return `eq-pack-${packId}`;
}

function withPackLock(task: (exclusive: boolean) => Promise<void>): Promise<void> {
  const locks: LockManager | null = "locks" in navigator ? navigator.locks : null;
  if (!locks) return task(false);
  return locks.request(PACK_LOCK, () => task(true));
}

async function probePack(pack: PackMirror): Promise<PackState> {
  try {
    const cacheName = packCacheName(pack.packId);
    if (!(await caches.has(cacheName))) return "incomplete";
    const staged = await caches.open(cacheName);
    return (await staged.keys()).length === pack.entries ? "intact" : "incomplete";
  } catch {
    return "unknown";
  }
}

async function usablePack(pack: PackMirror | null): Promise<PackMirror | null> {
  if (!pack || (await probePack(pack)) === "incomplete") return null;
  return pack;
}

async function deletePackUnlessRecorded(packId: string): Promise<void> {
  try {
    if ((await getActivePack())?.packId === packId) return;
    await caches.delete(packCacheName(packId));
  } catch {}
}

function extractPackId(packPath: string): string | null {
  const match = /pack\.([A-Za-z0-9_.-]+)\.json$/u.exec(packPath);
  return match?.[1] ?? null;
}

function decodeMirror(raw: unknown): PackMirror | null {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return null;
  const obj = raw as Record<string, unknown>;
  if (typeof obj.packId !== "string") return null;
  if (typeof obj.entries !== "number") return null;
  if (typeof obj.bytes !== "number") return null;
  if (typeof obj.savedAt !== "number") return null;
  return { packId: obj.packId, entries: obj.entries, bytes: obj.bytes, savedAt: obj.savedAt };
}

function decodeOfflineManifest(raw: unknown): OfflineManifest | null {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return null;
  const o = raw as Record<string, unknown>;
  if (typeof o.pack !== "string") return null;
  if (typeof o.bytes !== "number" || !Number.isFinite(o.bytes)) return null;
  if (typeof o.entries !== "number" || !Number.isFinite(o.entries)) return null;
  const manifest: OfflineManifest = {
    pack: o.pack,
    bytes: o.bytes,
    entries: o.entries,
  };
  if (typeof o.appVersion === "string") manifest.appVersion = o.appVersion;
  return manifest;
}

class OfflineStore {
  #status = $state<OfflineStatus>("idle");
  #progress = $state(0);
  #usage = $state<number | null>(null);
  #quota = $state<number | null>(null);
  #activePack = $state.raw<PackMirror | null>(null);
  #busy = $state(false);
  #run = $state(0);
  #hydrated = false;
  #reconcilePending = false;
  #generation = 0;

  get status(): OfflineStatus {
    return this.#status;
  }
  get progress(): number {
    return this.#progress;
  }
  get usage(): number | null {
    return this.#usage;
  }
  get quota(): number | null {
    return this.#quota;
  }
  get activePack(): PackMirror | null {
    return this.#activePack;
  }
  get busy(): boolean {
    return this.#busy;
  }
  get run(): number {
    return this.#run;
  }
  get pct(): number {
    return Math.round(this.#progress * 100);
  }

  hydrate(): void {
    if (this.#hydrated || !browser) return;
    this.#hydrated = true;

    const mirror = decodeMirror(readJSON(MIRROR_KEY));
    if (mirror) {
      this.#activePack = mirror;
      this.#status = "active";
    }

    void this.refreshEstimate();
    void this.#reconcile();
  }

  async refreshEstimate(): Promise<void> {
    if (!browser || !navigator.storage?.estimate) return;
    try {
      const estimate = await navigator.storage.estimate();
      this.#usage = estimate.usage ?? null;
      this.#quota = estimate.quota ?? null;
    } catch {}
  }

  #mirror(): void {
    if (!browser) return;
    writeJSON(MIRROR_KEY, this.#activePack);
  }

  #show(pack: PackMirror | null): void {
    this.#activePack = pack;
    this.#mirror();
    this.#status = pack ? "active" : "idle";
  }

  async #reconcile(): Promise<void> {
    const generation = this.#generation;
    let active: PackMirror | null;
    try {
      active = await getActivePack();
    } catch {
      this.#scheduleReconcileRetry();
      return;
    }
    if (!active) {
      if (generation !== this.#generation) return;
      if (this.#activePack) this.#show(null);
      return;
    }
    const state = await probePack(active);
    if (state === "unknown") {
      this.#scheduleReconcileRetry();
      return;
    }
    if (generation !== this.#generation) return;
    if (state === "incomplete") {
      await this.#clearIncompletePack(generation);
      return;
    }
    if (this.#activePack?.packId !== active.packId) {
      this.#activePack = active;
      this.#mirror();
    }
    this.#status = "active";
    void this.#bootCheck();
  }

  #scheduleReconcileRetry(): void {
    if (this.#reconcilePending) return;
    this.#reconcilePending = true;
    setTimeout(() => {
      this.#reconcilePending = false;
      void this.#reconcile();
    }, 30_000);
  }

  async #clearIncompletePack(generation: number): Promise<void> {
    try {
      await withPackLock((exclusive) => this.#discardIncompletePack(generation, exclusive));
    } catch {
      this.#scheduleReconcileRetry();
    }
  }

  async #discardIncompletePack(generation: number, exclusive: boolean): Promise<void> {
    const active = await getActivePack();
    const state = active ? await probePack(active) : "incomplete";
    if (state === "unknown") {
      this.#scheduleReconcileRetry();
      return;
    }
    if (active && state === "incomplete" && exclusive) {
      await clearActivePack();
      await caches.delete(packCacheName(active.packId)).catch(() => {});
    }
    if (generation !== this.#generation) return;
    this.#show(state === "intact" ? active : null);
    if (state === "intact") void this.#bootCheck();
  }

  async #bootCheck(): Promise<void> {
    try {
      const response = await fetch("/offline/manifest.json", MANIFEST_FETCH);
      if (!response.ok) return;
      const manifest = decodeOfflineManifest(await response.json());
      if (!manifest) return;
      const packId = extractPackId(manifest.pack);
      if (packId && this.#activePack && packId !== this.#activePack.packId) {
        void this.#enable(manifest);
      }
    } catch {}
  }

  enable(): Promise<void> {
    return this.#enable(null);
  }

  async #resolveManifest(previousPackId: string | null): Promise<OfflineManifest | null> {
    const manifestResponse = await fetch("/offline/manifest.json", MANIFEST_FETCH);
    if (manifestResponse.status === 404 && !previousPackId) {
      this.#status = "unavailable";
      return null;
    }
    if (!manifestResponse.ok) throw new Error(`manifest ${manifestResponse.status}`);
    const decoded = decodeOfflineManifest(await manifestResponse.json());
    if (!decoded) throw new Error("manifest malformed");
    return decoded;
  }

  async #stagePack(targetPackId: string, text: string, totalEntries: number): Promise<void> {
    const { entries, bodies } = decodePack(text);
    const cache = await caches.open(packCacheName(targetPackId));
    const keys = Object.keys(entries);
    let staged = 0;
    for (const key of keys) {
      const bodyIndex = entries[key];
      const body = bodyIndex === undefined ? undefined : bodies[bodyIndex];
      if (body === undefined) throw new Error(`pack entry ${key} has no body`);
      await cache.put(new Request(key), new Response(body, { headers: { "content-type": "application/json" } }));
      staged += 1;
      this.#progress = 0.9 + 0.1 * (staged / keys.length);
    }
    if (staged !== keys.length) throw new Error(`staged ${staged} != ${keys.length}`);
    if (staged !== totalEntries) throw new Error(`staged count ${staged} != manifest ${totalEntries}`);
  }

  async #downloadPackText(targetPackId: string, totalBytes: number): Promise<string> {
    const packResponse = await fetch(`/offline/pack.${targetPackId}.json`);
    if (!packResponse.ok || !packResponse.body) throw new Error(`pack fetch ${packResponse.status}`);
    const received = await this.#streamAccumulate(packResponse.body, totalBytes);
    if (received.byteLength !== totalBytes) {
      throw new Error(`pack size ${received.byteLength} != ${totalBytes}`);
    }
    return new TextDecoder().decode(received);
  }

  async #enable(upgrade: OfflineManifest | null): Promise<void> {
    if (!browser || this.#busy) return;
    this.#busy = true;
    try {
      await withPackLock((exclusive) => this.#install(upgrade, exclusive));
    } catch {
      this.#status = this.#activePack ? "active" : "error";
    } finally {
      this.#busy = false;
      this.#generation += 1;
    }
  }

  async #install(upgrade: OfflineManifest | null, exclusive: boolean): Promise<void> {
    const recorded = await getActivePack();
    const previous = await usablePack(recorded);
    this.#show(previous);
    if (upgrade && !previous) return;
    let targetPackId: string | null = null;
    try {
      const manifest = upgrade ?? (await this.#resolveManifest(previous?.packId ?? null));
      if (!manifest) return;
      targetPackId = extractPackId(manifest.pack);
      if (!targetPackId) throw new Error("manifest missing pack id");
      if (previous?.packId === targetPackId) {
        this.#progress = 1;
        return;
      }
      await this.#replacePack(targetPackId, manifest, recorded);
    } catch {
      if (targetPackId && exclusive) await deletePackUnlessRecorded(targetPackId);
      this.#status = previous ? "active" : "error";
    }
  }

  async #replacePack(targetPackId: string, manifest: OfflineManifest, recorded: PackMirror | null): Promise<void> {
    this.#run += 1;
    this.#status = "downloading";
    this.#progress = 0;
    const text = await this.#downloadPackText(targetPackId, manifest.bytes);
    this.#status = "staging";
    await this.#stagePack(targetPackId, text, manifest.entries);
    const record: PackMirror = {
      packId: targetPackId,
      entries: manifest.entries,
      bytes: manifest.bytes,
      savedAt: Date.now(),
    };
    await setActivePack(record);
    if (recorded && recorded.packId !== targetPackId) await deletePackUnlessRecorded(recorded.packId);
    this.#show(record);
    this.#progress = 1;
    void this.refreshEstimate();
  }

  async #streamAccumulate(body: ReadableStream<Uint8Array>, totalBytes: number): Promise<Uint8Array> {
    const reader = body.getReader();
    const chunks: Uint8Array[] = [];
    let received = 0;
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      if (value) {
        chunks.push(value);
        received += value.byteLength;
        this.#progress = totalBytes > 0 ? Math.min(0.9, (received / totalBytes) * 0.9) : 0;
      }
    }
    const out = new Uint8Array(received);
    let offset = 0;
    for (const chunk of chunks) {
      out.set(chunk, offset);
      offset += chunk.byteLength;
    }
    return out;
  }

  async disable(): Promise<void> {
    if (!browser || this.#busy) return;
    this.#busy = true;
    try {
      await withPackLock(() => this.#uninstall());
    } catch {
      this.#status = "error";
    } finally {
      this.#busy = false;
      this.#generation += 1;
    }
  }

  async #uninstall(): Promise<void> {
    const shownPackId = this.#activePack?.packId;
    const recorded = await getActivePack();
    await clearActivePack();
    for (const packId of uniq(compact([recorded?.packId, shownPackId]))) {
      await caches.delete(packCacheName(packId)).catch(() => {});
    }
    this.#show(null);
    this.#progress = 0;
    void this.refreshEstimate();
  }
}

export function createOfflineStore(): OfflineStore {
  return new OfflineStore();
}

export const offline = createOfflineStore();
