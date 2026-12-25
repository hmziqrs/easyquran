/// <reference types="@sveltejs/kit" />
/// <reference lib="webworker" />

import { dev, version } from "$app/env";
import { assets, immutable } from "$app/manifest";
import { resolve } from "$app/paths";

import { PUSH_TITLE, PUSH_BODY, PUSH_TAG } from "./lib/firebase/push-privacy";
import { normalizeDataKey } from "./lib/offline/keys";
import {
  SKIP_WAITING,
  APP_READY,
  UPDATE_TAKEOVER,
  PURGE_USER_CACHES,
  PURGE_ACK,
  STORAGE_STATS,
  STORAGE_STATS_ACK,
  VERSION_QUERY,
  VERSION_RESULT,
  SW_BROADCAST_CHANNEL,
  type ClientToSwMessage,
  type StorageLayerStats,
  type SwToClientMessage,
} from "./lib/offline/messages";
import { openIdb, idbGet, idbPut, idbDelete, idbScan } from "./lib/workers/idb";

const selfAny = self as unknown;
const sw = selfAny as ServiceWorkerGlobalScope;

const APP_ENTRY = immutable
  .find((entry) => entry.path.includes("/entry/app."))
  ?.path.split("/")
  .pop();
const APP_CACHE = ["eq-app", version, APP_ENTRY].filter(Boolean).join("-");
export const PAGES_CACHE = "eq-pages-v1";
export const DATA_CACHE = "eq-data-v1";

const META_DB = "easyquran-sw-meta";
const META_STORE = "meta";

export const PRUNE_GRACE_MS = 10 * 60 * 1000;
export const PRUNE_DEADLINE_KEY = "pruneDeadline";

const resolveAny = resolve as unknown;
const resolvePath = resolveAny as (pathname: string) => string;
const SHELL_HOME = resolvePath("");
const SHELL_SURAH = resolvePath("surah");
const SHELL_HOME_AR = resolvePath("ar/");
const CRITICAL_SHELLS: readonly string[] = [SHELL_HOME, SHELL_SURAH];
const OPTIONAL_SHELLS: readonly string[] = [SHELL_HOME_AR, resolvePath("ar/surah")];
const SHELLS = new Set<string>([...CRITICAL_SHELLS, ...OPTIONAL_SHELLS]);
const ENV_MODULE = resolvePath("_app/env.js");
const QURAN_DATA = resolvePath("quran-meta/quran-data.json");
const NAV_TIMEOUT_MS = 3500;
export const PAGES_MAX = 300;
export const DATA_MAX = 400;
export const DATA_BUDGET_BYTES = 32 * 1024 * 1024;
const MAINTENANCE_CONCURRENCY = 6;
const PRECACHE_CONCURRENCY = 6;
const PRECACHE_ATTEMPTS = 2;

const PRECACHE_EXCLUDED_NAMES = new Set(["_headers", "_redirects", "robots.txt", "og.png"]);
const PRECACHE_EXCLUDED_PREFIXES: readonly string[] = ["quran-meta/", "icons/oauth/", "og/"];

function isPrecacheExcluded(path: string): boolean {
  const rel = path.replace(/^\/+/, "");
  if (PRECACHE_EXCLUDED_NAMES.has(rel)) return true;
  if (PRECACHE_EXCLUDED_PREFIXES.some((prefix) => rel.startsWith(prefix))) return true;
  return rel.split("/").some((segment) => segment.startsWith("."));
}

const PRECACHE_FILES: string[] = [...immutable, ...assets]
  .filter((entry) => !isPrecacheExcluded(entry.path))
  .map((entry) => resolvePath(entry.path.replace(/^\/+/, "")));

const IMMUTABLE = new Set(PRECACHE_FILES);

export { normalizeDataKey };

export function isPending(res: Response): boolean {
  return res.headers.get("x-eq-translation-pending") === "1";
}

export function isCacheable(res: Response): boolean {
  const cc = res.headers.get("cache-control");
  if (cc && (/no-store/i.test(cc) || /private/i.test(cc))) return false;
  if (isPending(res)) return false;
  return true;
}

function db(): Promise<IDBDatabase> {
  return openIdb(META_DB, META_STORE);
}

async function metaGet<T>(key: string): Promise<T | undefined> {
  try {
    return await idbGet<T>(await db(), META_STORE, key);
  } catch {
    return undefined;
  }
}

async function metaSet(key: string, value: unknown): Promise<void> {
  try {
    await idbPut(await db(), META_STORE, value, key);
  } catch {}
}

async function metaDel(key: string): Promise<void> {
  try {
    await idbDelete(await db(), META_STORE, key);
  } catch {}
}

async function metaScan<T>(prefix: string): Promise<Record<string, T>> {
  try {
    return await idbScan<T>(await db(), META_STORE, prefix);
  } catch {
    return {};
  }
}

interface DataMetaEntry {
  key: string;
  lastUsed: number;
  sizeBytes: number;
}

const DATA_META_PREFIX = "data:";

function dataMetaId(key: string): string {
  return `${DATA_META_PREFIX}${key}`;
}

async function measureResponseSize(res: Response): Promise<number> {
  try {
    return (await res.clone().arrayBuffer()).byteLength;
  } catch {
    return 0;
  }
}

let dataMetaLock: Promise<void> = Promise.resolve();
function serializeDataMeta(fn: () => Promise<void>): Promise<void> {
  const next = dataMetaLock.then(fn, fn);
  dataMetaLock = next.catch(() => undefined);
  return next;
}

let recencyLock: Promise<void> = Promise.resolve();
function serializeRecency(fn: () => Promise<void>): Promise<void> {
  const next = recencyLock.then(fn, fn);
  recencyLock = next.catch(() => undefined);
  return next;
}

async function rawDataMetaDel(key: string): Promise<void> {
  try {
    await idbDelete(await db(), META_STORE, dataMetaId(key));
  } catch {}
}

async function rawDataMetaSet(entry: DataMetaEntry): Promise<void> {
  try {
    await idbPut(await db(), META_STORE, entry, dataMetaId(entry.key));
  } catch {}
}

async function rawDataMetaGet(key: string): Promise<DataMetaEntry | undefined> {
  try {
    return await idbGet<DataMetaEntry>(await db(), META_STORE, dataMetaId(key));
  } catch {
    return undefined;
  }
}

async function rawDataMetaScan(): Promise<Map<string, DataMetaEntry>> {
  const obj = await metaScan<DataMetaEntry>(DATA_META_PREFIX);
  return new Map(Object.entries(obj));
}

export async function recordDataEntry(key: string, res: Response): Promise<void> {
  const sizeBytes = await measureResponseSize(res);
  const lastUsed = Date.now();
  return serializeDataMeta(() => rawDataMetaSet({ key, lastUsed, sizeBytes }));
}

export function touchDataMeta(key: string): Promise<void> {
  return serializeDataMeta(async () => {
    const existing = await rawDataMetaGet(key);
    if (!existing) return;
    await rawDataMetaSet({ key, lastUsed: Date.now(), sizeBytes: existing.sizeBytes });
  });
}

export function deleteDataMeta(key: string): Promise<void> {
  return serializeDataMeta(() => rawDataMetaDel(key));
}

export function purgeAllDataMeta(): Promise<void> {
  return serializeDataMeta(async () => {
    const entries = await rawDataMetaScan();
    await Promise.all([...entries.keys()].map((key) => rawDataMetaDel(key)));
  });
}

export async function purgeUserCachesHandler(port?: MessagePort): Promise<void> {
  try {
    await caches.delete(PAGES_CACHE);
    await caches.delete(DATA_CACHE);
    await purgeAllDataMeta();
    await serializeRecency(() => metaSet("recency", {}));
  } catch {}
  if (port) {
    try {
      port.postMessage({ type: PURGE_ACK } satisfies SwToClientMessage);
    } catch {}
  }
}

const EMPTY_LAYER_STATS: StorageLayerStats = Object.freeze({ entries: 0, bytes: 0 });

async function measurePagesCache(): Promise<StorageLayerStats> {
  const pages = await caches.open(PAGES_CACHE);
  const reqs = [...(await pages.keys())];
  const sizes = reqs.map(() => 0);
  await pool(reqs, MAINTENANCE_CONCURRENCY, async (req, index) => {
    const res = await pages.match(req).catch(() => undefined);
    if (!res) return;
    sizes[index] = await measureResponseSize(res);
  });
  let bytes = 0;
  for (const size of sizes) bytes += size;
  return { entries: reqs.length, bytes };
}

async function measureDataCache(): Promise<StorageLayerStats> {
  const meta = await rawDataMetaScan();
  const data = await caches.open(DATA_CACHE);
  const cacheKeys = new Set<string>();
  for (const req of await data.keys()) cacheKeys.add(normalizeDataKey(req.url));
  let bytes = 0;
  let entries = 0;
  for (const [key, entry] of meta) {
    if (!cacheKeys.has(key)) continue;
    bytes += entry.sizeBytes;
    entries += 1;
  }
  return { entries, bytes };
}

export async function computeStorageStats(): Promise<{
  pages: StorageLayerStats;
  data: StorageLayerStats;
}> {
  const [pages, data] = await Promise.all([
    measurePagesCache().catch(() => EMPTY_LAYER_STATS),
    measureDataCache().catch(() => EMPTY_LAYER_STATS),
  ]);
  return { pages, data };
}

export async function storageStatsHandler(port?: MessagePort): Promise<void> {
  const stats = await computeStorageStats();
  if (!port) return;
  try {
    port.postMessage({
      type: STORAGE_STATS_ACK,
      pages: stats.pages,
      data: stats.data,
    } satisfies SwToClientMessage);
  } catch {}
}

export async function enforceDataBoundsInner(): Promise<void> {
  const data = await caches.open(DATA_CACHE);
  const meta = await rawDataMetaScan();
  const cacheReqs = await data.keys();
  const cacheKeys = new Set<string>();
  for (const req of cacheReqs) cacheKeys.add(normalizeDataKey(req.url));

  for (const key of meta.keys()) {
    if (!cacheKeys.has(key)) {
      await rawDataMetaDel(key);
      meta.delete(key);
    }
  }
  const missingMeta: string[] = [];
  for (const key of cacheKeys) if (!meta.has(key)) missingMeta.push(key);

  const entries = [...meta.values()].sort((a, b) => a.lastUsed - b.lastUsed);
  let totalBytes = 0;
  for (const e of entries) totalBytes += e.sizeBytes;
  let count = cacheKeys.size;

  for (const entry of entries) {
    if (count <= DATA_MAX && totalBytes <= DATA_BUDGET_BYTES) break;
    const deleted = await data.delete(new Request(entry.key)).catch(() => false);
    await rawDataMetaDel(entry.key);
    if (deleted) count--;
    totalBytes -= entry.sizeBytes;
  }
  for (const key of missingMeta) {
    if (count <= DATA_MAX) break;
    const deleted = await data.delete(new Request(key)).catch(() => false);
    if (deleted) count--;
  }
}

export function enforceDataBounds(): Promise<void> {
  return serializeDataMeta(enforceDataBoundsInner);
}

export function readDataMeta(key: string): Promise<DataMetaEntry | undefined> {
  return rawDataMetaGet(key);
}

export function scanDataMeta(): Promise<Map<string, DataMetaEntry>> {
  return rawDataMetaScan();
}

let broadcastChannel: BroadcastChannel | null = null;
function getBroadcast(): BroadcastChannel | null {
  if (broadcastChannel) return broadcastChannel;
  try {
    broadcastChannel = new BroadcastChannel(SW_BROADCAST_CHANNEL);
  } catch {
    broadcastChannel = null;
  }
  return broadcastChannel;
}

async function pool<T>(items: T[], limit: number, worker: (item: T, index: number) => Promise<void>): Promise<void> {
  let next = 0;
  async function run(): Promise<void> {
    while (true) {
      const i = next;
      next++;
      if (i >= items.length) return;
      const item = items[i];
      if (item !== undefined) await worker(item, i);
    }
  }
  const runners: Promise<void>[] = [];
  for (let k = 0; k < Math.min(limit, items.length); k++) runners.push(run());
  await Promise.all(runners);
}

sw.addEventListener("install", (event) => {
  event.waitUntil(precache());
});

async function precache(): Promise<void> {
  const cache = await caches.open(APP_CACHE);
  const critical = new Set<string>([QURAN_DATA]);
  for (const shell of CRITICAL_SHELLS) {
    const html = await precacheShell(cache, shell);
    for (const ref of bootReferences(html, shell)) critical.add(ref);
  }
  await pool([...critical], PRECACHE_CONCURRENCY, (url) => precacheOne(cache, url));

  const rest = [...PRECACHE_FILES, ...OPTIONAL_SHELLS].filter((url) => !critical.has(url));
  let failed = 0;
  await pool(rest, PRECACHE_CONCURRENCY, async (url) => {
    try {
      await precacheOne(cache, url);
    } catch {
      failed++;
    }
  });
  void failed;
}

async function precacheFetch(url: string): Promise<Response> {
  let lastError: Error | null = null;
  for (let attempt = 0; attempt < PRECACHE_ATTEMPTS; attempt++) {
    try {
      const res = await fetch(url, { cache: "no-cache", credentials: "same-origin" });
      if (res.ok && res.type !== "opaqueredirect") return res;
      lastError = new Error(`precache ${url} failed: ${res.status}`);
    } catch (err) {
      lastError = err instanceof Error ? err : new Error(`precache ${url} failed`);
    }
  }
  throw lastError ?? new Error(`precache ${url} failed`);
}

const IMMUTABLE_DIR = resolvePath("_app/immutable/");

async function precacheOne(cache: Cache, url: string): Promise<void> {
  if (url.startsWith(IMMUTABLE_DIR)) {
    if (await cache.match(url)) return;
    const prior = await matchOtherAppCaches(url);
    if (prior) {
      await cache.put(url, prior);
      return;
    }
  }
  const res = await precacheFetch(url);
  await cache.put(url, await storable(res));
}

async function precacheShell(cache: Cache, url: string): Promise<string> {
  const res = await precacheFetch(url);
  let html = "";
  try {
    html = await res.clone().text();
  } catch {}
  await cache.put(url, await storable(res));
  return html;
}

const BOOT_REF_PATTERN = /(?:href|src)="([^"]+)"|import\(\s*"([^"]+)"\s*\)/g;

function bootReferences(html: string, shellUrl: string): string[] {
  const base = new URL(shellUrl, sw.location.origin);
  const out: string[] = [];
  for (const match of html.matchAll(BOOT_REF_PATTERN)) {
    const raw = match[1] ?? match[2];
    if (!raw) continue;
    let resolved: URL;
    try {
      resolved = new URL(raw, base);
    } catch {
      continue;
    }
    if (resolved.origin !== sw.location.origin) continue;
    const path = resolved.pathname;
    if (path === ENV_MODULE || IMMUTABLE.has(path)) out.push(path);
  }
  return out;
}

async function storable(res: Response): Promise<Response> {
  if (!res.redirected && !res.headers.has("vary")) return res;
  const headers = new Headers(res.headers);
  headers.delete("vary");
  headers.delete("content-encoding");
  headers.delete("content-length");
  return new Response(await res.blob(), {
    status: res.status,
    statusText: res.statusText,
    headers,
  });
}

async function matchOtherAppCaches(url: string): Promise<Response | undefined> {
  const names = (await caches.keys()).filter((k) => k.startsWith("eq-app-") && k !== APP_CACHE);
  for (const name of names) {
    const hit = await (await caches.open(name)).match(url, { ignoreVary: true });
    if (hit) return hit;
  }
  return undefined;
}

sw.addEventListener("activate", (event) => {
  event.waitUntil(activate());
});

async function activate(): Promise<void> {
  await clearClientAcks();
  await sw.clients.claim();
  const keys = await caches.keys();
  const priorExisted = keys.some((k) => k.startsWith("eq-app-") && k !== APP_CACHE);
  const prev = await metaGet<string>("installedVersion");
  if (prev && prev !== APP_CACHE) {
    await setCursor(null);
  }
  await metaSet("installedVersion", APP_CACHE);
  await purgeLegacyReaderPaths();
  void enforceDataBounds();
  await maybePruneAfterGrace();
  if (priorExisted) announceTakeover();
}

async function clearClientAcks(): Promise<void> {
  const acks = await metaScan<string>("ack:");
  await Promise.all(Object.keys(acks).map((id) => metaDel(`ack:${id}`)));
}

function isLegacyReaderPath(url: string): boolean {
  const pathname = new URL(url, sw.location.origin).pathname;
  return (
    pathname === "/en" ||
    pathname.startsWith("/en/") ||
    pathname === "/app" ||
    pathname.startsWith("/app/") ||
    pathname === "/ar/app" ||
    pathname.startsWith("/ar/app/")
  );
}

async function purgeLegacyReaderPaths(): Promise<void> {
  for (const cacheName of [PAGES_CACHE, DATA_CACHE]) {
    const cache = await caches.open(cacheName);
    const requests = await cache.keys();
    await Promise.all(
      requests.filter((request) => isLegacyReaderPath(request.url)).map((request) => cache.delete(request)),
    );
  }
  const dataMeta = await rawDataMetaScan();
  await Promise.all([...dataMeta.keys()].filter((url) => isLegacyReaderPath(url)).map((key) => rawDataMetaDel(key)));
  await serializeRecency(async () => {
    const recency = (await metaGet<Record<string, number>>("recency")) ?? {};
    let changed = false;
    for (const key of Object.keys(recency)) {
      if (isLegacyReaderPath(key)) {
        delete recency[key];
        changed = true;
      }
    }
    if (changed) await metaSet("recency", recency);
  });
}

function announceTakeover(): void {
  const message: SwToClientMessage = { type: UPDATE_TAKEOVER, version };
  void sw.clients
    .matchAll({ includeUncontrolled: true })
    .then((clients) => {
      for (const client of clients) client.postMessage(message);
    })
    .catch(() => {});
  const channel = getBroadcast();
  if (channel) {
    try {
      channel.postMessage(message);
    } catch {}
  }
}

function isClientToSw(m: unknown): m is ClientToSwMessage {
  if (!m || typeof m !== "object") return false;
  const type = (m as { type?: unknown }).type;
  return typeof type === "string";
}

function isClient(source: Client | ServiceWorker | MessagePort | null): source is Client {
  return source !== null && "id" in source;
}

export function versionQueryHandler(port?: MessagePort): void {
  if (!port) return;
  try {
    port.postMessage({ type: VERSION_RESULT, version } satisfies SwToClientMessage);
  } catch {}
}

sw.addEventListener("message", (event) => {
  if (!isClientToSw(event.data)) return;
  const data = event.data;
  switch (data.type) {
    case SKIP_WAITING:
      void sw.skipWaiting();
      void maybePruneAfterGrace();
      return;
    case APP_READY:
      void onAppReady(isClient(event.source) ? event.source : null, data.version);
      return;
    case VERSION_QUERY:
      versionQueryHandler(event.ports[0]);
      void maybePruneAfterGrace();
      return;
    case PURGE_USER_CACHES:
      void purgeUserCachesHandler(event.ports[0]);
      void maybePruneAfterGrace();
      return;
    case STORAGE_STATS:
      void storageStatsHandler(event.ports[0]);
      void maybePruneAfterGrace();
      break;
  }
});

export async function onAppReady(source: Client | null, pageVersion: string | undefined): Promise<void> {
  if (source) {
    await metaSet(`ack:${source.id}`, pageVersion ?? "");
  }
  await maybeFinalizeHandoff();
  await maybePruneAfterGrace();
  void runMaintenance();
}

export async function maybeFinalizeHandoff(): Promise<void> {
  const live = await sw.clients.matchAll({ includeUncontrolled: false });
  const liveIds = new Set(live.map((c) => c.id));
  const acks = await metaScan<string>("ack:");
  await Promise.all(
    Object.keys(acks)
      .filter((id) => !liveIds.has(id))
      .map((id) => metaDel(`ack:${id}`)),
  );
  if (live.length === 0) return;
  const allAcked = live.every((c) => acks[c.id] === version);
  if (!allAcked) return;
  await metaSet(PRUNE_DEADLINE_KEY, Date.now() + PRUNE_GRACE_MS);
}

export async function maybePruneAfterGrace(): Promise<void> {
  const deadline = await metaGet<number>(PRUNE_DEADLINE_KEY);
  if (deadline === undefined) return;
  if (Date.now() < deadline) return;
  const reg = sw.registration;
  if (reg && (reg.installing || reg.waiting)) return;
  const live = await sw.clients.matchAll({ includeUncontrolled: false });
  const acks = await metaScan<string>("ack:");
  const allAcked = live.every((c) => acks[c.id] === version);
  if (!allAcked) return;
  await pruneOldAppCaches();
  await metaDel(PRUNE_DEADLINE_KEY);
}

async function pruneOldAppCaches(): Promise<void> {
  const keys = await caches.keys();
  await Promise.all(keys.filter((k) => k.startsWith("eq-app-") && k !== APP_CACHE).map((k) => caches.delete(k)));
}

const BYPASS_EXACT_PATHS = new Set([
  "/firebase-config.js",
  "/_app/version.json",
  "/service-worker.js",
  "/offline/manifest.json",
]);

function shouldBypassFetch(url: URL): boolean {
  const { pathname } = url;
  if (pathname === "/quran" || pathname.startsWith("/quran/")) return true;
  if (pathname === "/_quran" || pathname.startsWith("/_quran/")) return true;
  if (url.hostname.endsWith("r2.easyquran.fyi")) return true;
  if (pathname.includes("/translations/")) return true;
  if (BYPASS_EXACT_PATHS.has(pathname)) return true;
  if (pathname.startsWith("/offline/pack.") && pathname.endsWith(".json")) return true;
  return url.origin === sw.location.origin && pathname.startsWith("/api/");
}

function respondForFetch(req: Request, url: URL): Promise<Response> | null {
  if (url.pathname.startsWith("/_app/immutable/")) return cacheFirstApp(req);
  const sameOrigin = url.origin === sw.location.origin;
  if (sameOrigin && url.pathname === ENV_MODULE) return networkFirstApp(req, url.pathname);
  if (req.mode === "navigate") return handleNavigation(req);
  if (sameOrigin && url.pathname.endsWith("/__data.json")) return handleData(req);
  if (sameOrigin && IMMUTABLE.has(url.pathname)) return cacheFirstApp(req);
  if (sameOrigin && !dev) return swrApp(req);
  return null;
}

sw.addEventListener("fetch", (event) => {
  const req = event.request;
  if (req.method !== "GET") return;
  const url = new URL(req.url);
  if (shouldBypassFetch(url)) return;
  const response = respondForFetch(req, url);
  if (response) event.respondWith(response);
});

export async function cacheFirstApp(req: Request): Promise<Response> {
  const cache = await caches.open(APP_CACHE);
  const hit = await cache.match(req, { ignoreVary: true });
  if (hit) return hit;
  try {
    const res = await fetch(req);
    if (res && res.ok && isCacheable(res)) {
      void cache.put(req, res.clone()).catch(() => {});
    }
    if (res.ok) return res;
    const prior = await matchOtherAppCaches(req.url).catch(() => undefined);
    return prior ?? res;
  } catch {
    const prior = await matchOtherAppCaches(req.url).catch(() => undefined);
    return prior ?? Response.error();
  }
}

async function networkFirstApp(req: Request, key: string): Promise<Response> {
  const cache = await caches.open(APP_CACHE);
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), NAV_TIMEOUT_MS);
  try {
    const res = await fetch(req, { signal: controller.signal });
    if (res.ok && isCacheable(res)) {
      await cache.put(key, await storable(res.clone())).catch(() => {});
    }
    return res;
  } catch {
  } finally {
    clearTimeout(timeout);
  }
  const hit = (await cache.match(key, { ignoreVary: true })) ?? (await matchOtherAppCaches(key).catch(() => undefined));
  if (hit) return hit;
  try {
    return await fetch(req);
  } catch {
    return Response.error();
  }
}

async function cachedShell(pathname: string): Promise<Response | undefined> {
  if (!SHELLS.has(pathname)) return undefined;
  const app = await caches.open(APP_CACHE);
  const hit = await app.match(new Request(pathname));
  if (hit) return hit;
  return matchOtherAppCaches(pathname);
}

async function cachedPage(key: string, pathname: string): Promise<Response | undefined> {
  const pages = await caches.open(PAGES_CACHE);
  const candidates = key === pathname ? [key] : [key, pathname];
  for (const candidate of candidates) {
    const hit = await pages.match(new Request(candidate));
    if (!hit) continue;
    if (isCacheable(hit)) return hit;
    await pages.delete(new Request(candidate)).catch(() => {});
  }
  return undefined;
}

const OFFLINE_COPY = {
  en: {
    lang: "en",
    dir: "ltr",
    title: "You're offline",
    body: "This page isn't saved on this device yet. Pages you've opened before still work offline.",
    home: "Home",
    surahs: "Surah list",
    homeHref: SHELL_HOME,
    surahsHref: SHELL_SURAH,
  },
  ar: {
    lang: "ar",
    dir: "rtl",
    title: "أنت غير متصل",
    body: "هذه الصفحة غير محفوظة على هذا الجهاز بعد. الصفحات التي فتحتها من قبل تعمل دون اتصال.",
    home: "الرئيسية",
    surahs: "قائمة السور",
    homeHref: SHELL_HOME_AR,
    surahsHref: resolvePath("ar/surah"),
  },
} as const;

export function offlineFallback(pathname: string): Response {
  const arabic = pathname === "/ar" || pathname.startsWith("/ar/");
  const copy = arabic ? OFFLINE_COPY.ar : OFFLINE_COPY.en;
  const html = `<!doctype html><html lang="${copy.lang}" dir="${copy.dir}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="color-scheme" content="light dark"><title>${copy.title}</title><style>body{font-family:system-ui,sans-serif;margin:0;min-height:100vh;display:grid;place-items:center;padding:16px;box-sizing:border-box}main{max-width:28rem;text-align:center}a{margin:0 .5rem}</style></head><body><main><h1>${copy.title}</h1><p>${copy.body}</p><p><a href="${copy.homeHref}">${copy.home}</a><a href="${copy.surahsHref}">${copy.surahs}</a></p></main><script>addEventListener("online",()=>location.reload())</script></body></html>`;
  return new Response(html, {
    status: 503,
    headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store" },
  });
}

async function offlineCopy(url: URL): Promise<Response | undefined> {
  return (await cachedShell(url.pathname)) ?? (await cachedPage(normalizeDataKey(url), url.pathname));
}

// why: a prerendered page links its assets relative to its own URL, so the browser has to move to the cached form.
async function slashTwinRedirect(rawUrl: string): Promise<Response | undefined> {
  const url = new URL(rawUrl);
  url.pathname = url.pathname.endsWith("/") ? url.pathname.slice(0, -1) : `${url.pathname}/`;
  return (await offlineCopy(url)) ? Response.redirect(url.href, 308) : undefined;
}

export async function handleNavigation(req: Request): Promise<Response> {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), NAV_TIMEOUT_MS);
  let network: Response | null = null;
  try {
    network = await fetch(req, { signal: controller.signal });
  } catch {
    network = null;
  } finally {
    clearTimeout(timeout);
  }

  const key = normalizeDataKey(req.url);

  if (network && network.ok && network.type !== "opaque" && isCacheable(network)) {
    await storePage(key, network);
    await touchRecency(req.url);
    return network;
  }
  if (network) return network;

  const cached = await offlineCopy(new URL(req.url));
  if (cached) {
    await touchRecency(req.url);
    return cached;
  }

  try {
    const retry = await fetch(req);
    if (retry.ok && retry.type !== "opaque" && isCacheable(retry)) {
      await storePage(key, retry);
      await touchRecency(req.url);
    }
    return retry;
  } catch {
    return (await slashTwinRedirect(req.url)) ?? offlineFallback(new URL(req.url).pathname);
  }
}

async function storePage(key: string, res: Response): Promise<void> {
  try {
    const pages = await caches.open(PAGES_CACHE);
    await pages.put(new Request(key), await storable(res.clone()));
  } catch {}
}

export async function handleData(req: Request): Promise<Response> {
  const key = normalizeDataKey(req.url);
  const data = await caches.open(DATA_CACHE);
  let hit = await data.match(key);

  if (hit && !isCacheable(hit)) {
    await data.delete(new Request(key)).catch(() => {});
    await deleteDataMeta(key);
    hit = undefined;
  }

  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), NAV_TIMEOUT_MS);
  const revalidate = fetch(req, { signal: controller.signal })
    .then(async (res) => {
      if (!res || !res.ok || !isCacheable(res)) return res;
      try {
        await data.put(new Request(key), res.clone());
        void recordDataEntry(key, res);
        void enforceDataBounds();
      } catch {
        await deleteDataMeta(key);
      }
      return res;
    })
    .catch(() => null)
    .finally(() => clearTimeout(timeout));

  if (hit) {
    void revalidate;
    void touchDataMeta(key);
    return hit;
  }

  const fresh = await revalidate;
  if (fresh && fresh.ok) return fresh;

  const activePack = await metaGet<{ packId?: string } | null>("activePack");
  const packId = activePack?.packId;
  if (packId) {
    const packName = `eq-pack-${packId}`;
    if (await caches.has(packName)) {
      const packHit = await caches.match(new Request(key), {
        cacheName: packName,
      });
      if (packHit) return packHit;
    }
  }
  try {
    return await fetch(req);
  } catch {
    return Response.error();
  }
}

async function swrApp(req: Request): Promise<Response> {
  const cache = await caches.open(APP_CACHE);
  const hit = await cache.match(req);
  const network = fetch(req)
    .then(async (res) => {
      if (res?.ok && isCacheable(res)) {
        try {
          await cache.put(req, res.clone());
        } catch {
          void 0;
        }
      }
      return res;
    })
    .catch(() => null);
  if (hit) {
    void network;
    return hit;
  }
  const fresh = await network;
  return fresh ?? Response.error();
}

function touchRecency(rawUrl: string): Promise<void> {
  const key = normalizeDataKey(rawUrl);
  return serializeRecency(async () => {
    const recency = (await metaGet<Record<string, number>>("recency")) ?? {};
    recency[key] = Date.now();
    await metaSet("recency", recency);
  });
}

let maintenanceInFlight = false;

type MaintenanceCursor = { stage: "pages" } | { stage: "data" } | { stage: "trim" } | { stage: "done" } | null;

async function setCursor(cursor: MaintenanceCursor): Promise<void> {
  await metaSet("maintenance", { cursor });
}

function normalizeCursor(raw: unknown): MaintenanceCursor {
  if (raw && typeof raw === "object") {
    const { stage } = raw as { stage?: unknown };
    if (stage === "pages" || stage === "data" || stage === "trim" || stage === "done") return { stage };
  }
  return null;
}

async function advanceMaintenance(
  cursor: MaintenanceCursor,
  attempted: number,
  successes: number,
): Promise<{ next: MaintenanceCursor; attempted: number; successes: number; done: boolean }> {
  if (cursor === null || cursor.stage === "pages") {
    const r = await revalidateCache(PAGES_CACHE, "pages");
    const next: MaintenanceCursor = { stage: "data" };
    await setCursor(next);
    return { next, attempted: attempted + r.attempted, successes: successes + r.successes, done: false };
  }
  if (cursor.stage === "data") {
    const r = await revalidateCache(DATA_CACHE, "data");
    const next: MaintenanceCursor = { stage: "trim" };
    await setCursor(next);
    return { next, attempted: attempted + r.attempted, successes: successes + r.successes, done: false };
  }
  if (cursor.stage === "trim") {
    await trimPages();
    await enforceDataBounds();
    if (attempted > 0 && successes === 0) {
      await setCursor(null);
      return { next: null, attempted, successes, done: true };
    }
    const next: MaintenanceCursor = { stage: "done" };
    await setCursor(next);
    return { next, attempted, successes, done: false };
  }
  return { next: cursor, attempted, successes, done: true };
}

async function runMaintenance(): Promise<void> {
  if (maintenanceInFlight) return;
  maintenanceInFlight = true;
  try {
    const meta = await metaGet<{ cursor: unknown }>("maintenance");
    let cursor: MaintenanceCursor = normalizeCursor(meta?.cursor);
    let successes = 0;
    let attempted = 0;
    for (;;) {
      const step = await advanceMaintenance(cursor, attempted, successes);
      cursor = step.next;
      attempted = step.attempted;
      successes = step.successes;
      if (step.done) return;
    }
  } finally {
    maintenanceInFlight = false;
  }
}

async function revalidateCache(
  cacheName: string,
  stage: "pages" | "data",
): Promise<{ successes: number; attempted: number }> {
  const cache = await caches.open(cacheName);
  const requests = await cache.keys();
  let successes = 0;
  await pool([...requests], MAINTENANCE_CONCURRENCY, async (request) => {
    try {
      const res = await fetch(request, { cache: "no-store" });
      if (res && res.ok && isCacheable(res)) {
        await cache.put(request, res.clone());
        if (stage === "data") void recordDataEntry(normalizeDataKey(request.url), res);
        successes++;
      }
    } catch {}
  });
  return { successes, attempted: requests.length };
}

async function trimPages(): Promise<void> {
  const cache = await caches.open(PAGES_CACHE);
  const reqs = await cache.keys();
  if (reqs.length <= PAGES_MAX) return;
  await serializeRecency(async () => {
    const recency = (await metaGet<Record<string, number>>("recency")) ?? {};
    const scored = reqs.map((req) => ({
      req,
      last: recency[normalizeDataKey(req.url)] ?? 0,
    }));
    scored.sort((a, b) => a.last - b.last);
    const evict = scored.slice(0, reqs.length - PAGES_MAX);
    const nextRecency = { ...recency };
    for (const { req } of evict) {
      await cache.delete(req).catch(() => {});
      const key = normalizeDataKey(req.url);
      delete nextRecency[key];
    }
    await metaSet("recency", nextRecency);
  });
}

function safeTarget(raw: unknown): string {
  if (typeof raw !== "string" || raw.length === 0) return "/";
  try {
    const u = new URL(raw, sw.location.origin);
    if (u.origin !== sw.location.origin) return "/";
    return `${u.pathname}${u.search}${u.hash}`;
  } catch {
    return "/";
  }
}

sw.addEventListener("push", (event) => {
  event.waitUntil(
    sw.registration.showNotification(PUSH_TITLE, {
      body: PUSH_BODY,
      icon: "/icons/icon-192.png",
      badge: "/icons/badge-96.png",
      tag: PUSH_TAG,
      data: { url: "/account" },
    }),
  );
});

sw.addEventListener("notificationclick", (event) => {
  event.notification.close();
  const target: string = safeTarget(event.notification?.data?.url);
  event.waitUntil(
    (async () => {
      const all = await sw.clients.matchAll({ type: "window", includeUncontrolled: true });
      for (const client of all) {
        await client.focus();
        try {
          await client.navigate(target);
        } catch {
          void 0;
        }
        return;
      }
      await sw.clients.openWindow(target);
    })(),
  );
});
