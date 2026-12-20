import { untrack } from "svelte";

import type {
  StackedSourceState,
  StackedTranslation,
  StackedTranslationsByVerse,
  TranslationCatalogueEntry,
  VerseKey,
} from "#lib/data/quran-types.js";
import { LOCAL_HEDGE_BUDGET_MS } from "#lib/quran/fetch.js";
import type { WorkerStatus } from "#lib/quran/protocol.js";
import type { AyahCoordinateValidator } from "#lib/quran/wire.js";
import { quranWorker } from "#lib/quran/worker-client.js";
import { stackedTranslations } from "#lib/stores/stacked-translations.svelte.js";

export interface StackedControllerState {
  readonly byVerse: StackedTranslationsByVerse;
  readonly order: readonly string[];
  readonly status: ReadonlyMap<string, StackedSourceState>;
}

export interface StackedController {
  readonly state: StackedControllerState;
  sync(): void;
  dispose(): void;
}

export interface CreateStackedTranslationsOptions {
  readonly from: () => number;
  readonly to: () => number;
  readonly validator: () => AyahCoordinateValidator | null;
  readonly routeSourceId: () => string | null;
  readonly catalogue: () => readonly TranslationCatalogueEntry[];
  readonly routeKey: () => string;
  readonly ids?: () => readonly string[];
}

const ERROR_RETRY_DELAYS_MS: readonly number[] = [1200, 4000, 9000];
const WARM_RETRY_CAP = 3;

function mergeTranslationRange(
  current: Map<VerseKey, StackedTranslation[]>,
  id: string,
  meta: TranslationCatalogueEntry,
  ayahs: readonly { readonly key: VerseKey; readonly text: string }[],
): Map<VerseKey, StackedTranslation[]> {
  const next = new Map(current);
  for (const ayah of ayahs) {
    const existing = next.get(ayah.key) ?? [];
    const filtered = existing.filter((t) => t.sourceId !== id);
    filtered.push({
      sourceId: id,
      name: meta.name,
      translator: meta.translator,
      language: meta.language,
      languageCode: meta.languageCode,
      direction: meta.direction,
      text: ayah.text,
    });
    next.set(ayah.key, filtered);
  }
  return next;
}

function sameStringList(a: readonly string[], b: readonly string[]): boolean {
  return a.length === b.length && a.every((id, i) => id === b[i]);
}

function pruneStatus(
  current: Map<string, StackedSourceState>,
  extras: readonly string[],
): { next: Map<string, StackedSourceState>; dropped: string[] } {
  const next = new Map(current);
  const dropped: string[] = [];
  for (const id of next.keys()) {
    if (!extras.includes(id)) {
      next.delete(id);
      dropped.push(id);
    }
  }
  return { next, dropped };
}

class StackedTranslationsRunner implements StackedController {
  byVerse = $state<Map<VerseKey, StackedTranslation[]>>(new Map());
  order = $state<string[]>([]);
  status = $state<Map<string, StackedSourceState>>(new Map());
  readonly state: StackedControllerState;

  private readonly opts: CreateStackedTranslationsOptions;
  private gen = 0;
  private disposed = false;
  private prevRoute = "";
  private lastFrom = -1;
  private lastTo = -1;
  private readonly metaCache = new Map<string, TranslationCatalogueEntry>();
  private readonly retryAttempts = new Map<string, number>();
  private readonly retryTimers = new Map<string, ReturnType<typeof setTimeout>>();
  private readonly warmRetries = new Map<string, number>();
  private readonly requestSeq = new Map<string, number>();
  private readonly inFlight = new Map<string, AbortController>();
  private stopWorkerStatus: (() => void) | null = null;

  constructor(opts: CreateStackedTranslationsOptions) {
    this.opts = opts;
    const runner = {
      getByVerse: () => this.byVerse,
      getOrder: () => this.order,
      getStatus: () => this.status,
    };
    this.state = {
      get byVerse() {
        return runner.getByVerse();
      },
      get order() {
        return runner.getOrder();
      },
      get status() {
        return runner.getStatus();
      },
    };
  }

  private metaFor(id: string): TranslationCatalogueEntry | undefined {
    const cached = this.metaCache.get(id);
    if (cached) return cached;
    const found = this.opts.catalogue().find((entry) => entry.id === id);
    if (found) this.metaCache.set(id, found);
    return found;
  }

  private setStatus(id: string, value: StackedSourceState): void {
    const next = new Map(this.status);
    next.set(id, value);
    this.status = next;
  }

  private clearErrorRetry(id: string): void {
    const timer = this.retryTimers.get(id);
    if (timer !== undefined) clearTimeout(timer);
    this.retryTimers.delete(id);
    this.retryAttempts.delete(id);
  }

  private abortInFlight(id: string): void {
    const controller = this.inFlight.get(id);
    if (!controller) return;
    controller.abort();
    this.inFlight.delete(id);
  }

  private scheduleErrorRetry(id: string, fromVal: number, toVal: number, validator: AyahCoordinateValidator): void {
    const attempt = this.retryAttempts.get(id) ?? 0;
    const delay = ERROR_RETRY_DELAYS_MS[attempt];
    if (delay === undefined) return;
    this.retryAttempts.set(id, attempt + 1);
    const startGen = this.gen;
    const timer = setTimeout(() => {
      this.retryTimers.delete(id);
      if (this.disposed || startGen !== this.gen) return;
      if (untrack(() => this.status.get(id)) !== "error") return;
      this.fetchExtra(id, fromVal, toVal, validator);
    }, delay);
    this.retryTimers.set(id, timer);
  }

  private fetchExtra(id: string, fromVal: number, toVal: number, validator: AyahCoordinateValidator): void {
    const startGen = this.gen;
    const token = (this.requestSeq.get(id) ?? 0) + 1;
    this.requestSeq.set(id, token);
    this.inFlight.get(id)?.abort();
    const controller = new AbortController();
    this.inFlight.set(id, controller);
    const stale = (): boolean => this.disposed || startGen !== this.gen || this.requestSeq.get(id) !== token;
    const settle = (): void => {
      if (this.inFlight.get(id) === controller) this.inFlight.delete(id);
    };
    quranWorker
      .readRange(fromVal, toVal, validator, id, undefined, {
        hedgeAfterMs: LOCAL_HEDGE_BUDGET_MS,
        signal: controller.signal,
      })
      .then((range) => {
        settle();
        if (stale()) return;
        const meta = this.metaFor(id);
        if (!meta) {
          this.setStatus(id, "error");
          this.scheduleErrorRetry(id, fromVal, toVal, validator);
          return;
        }
        this.byVerse = mergeTranslationRange(this.byVerse, id, meta, range.ayahs);
        this.setStatus(id, "ready");
        this.clearErrorRetry(id);
        this.warmRetries.delete(id);
      })
      .catch(() => {
        settle();
        if (stale()) return;
        this.setStatus(id, "error");
        this.scheduleErrorRetry(id, fromVal, toVal, validator);
      });
  }

  private retryColdExtras(): void {
    const validator = this.opts.validator();
    if (!validator || this.lastFrom < 1 || this.lastTo < this.lastFrom) return;
    for (const id of untrack(() => this.order)) {
      if (untrack(() => this.status.get(id)) !== "error") continue;
      if (this.inFlight.has(id)) continue;
      const attempts = this.warmRetries.get(id) ?? 0;
      if (attempts >= WARM_RETRY_CAP) continue;
      this.warmRetries.set(id, attempts + 1);
      this.clearErrorRetry(id);
      this.fetchExtra(id, this.lastFrom, this.lastTo, validator);
    }
  }

  private readonly handleWorkerStatus = (workerStatus: WorkerStatus, detail?: string): void => {
    if (this.disposed) return;
    if (workerStatus === "translation-fetch-failed") {
      if (detail !== undefined) this.retryAttempts.delete(detail);
      return;
    }
    if (workerStatus !== "ready") return;
    this.retryColdExtras();
  };

  private ensureWorkerStatusSubscription(): void {
    if (this.stopWorkerStatus || this.disposed) return;
    this.stopWorkerStatus = quranWorker.onStatus?.(this.handleWorkerStatus) ?? null;
  }

  sync(): void {
    this.ensureWorkerStatusSubscription();
    const route = this.opts.routeKey();
    const fromVal = this.opts.from();
    const toVal = this.opts.to();
    const routeSourceId = this.opts.routeSourceId();
    const extras = (this.opts.ids?.() ?? stackedTranslations.activeIds).filter((id) => id !== routeSourceId);

    if (
      !sameStringList(
        untrack(() => this.order),
        extras,
      )
    ) {
      this.order = extras;
      const pruned = untrack(() => pruneStatus(this.status, extras));
      this.status = pruned.next;
      for (const id of pruned.dropped) {
        this.clearErrorRetry(id);
        this.abortInFlight(id);
        this.warmRetries.delete(id);
      }
    }

    if (route !== this.prevRoute) {
      this.prevRoute = route;
      this.gen++;
      this.byVerse = new Map();
      this.status = new Map();
      for (const id of this.retryTimers.keys()) this.clearErrorRetry(id);
      this.warmRetries.clear();
    }

    const validator = this.opts.validator();
    if (!validator) return;

    const rangeChanged = fromVal !== this.lastFrom || toVal !== this.lastTo;
    this.lastFrom = fromVal;
    this.lastTo = toVal;

    for (const id of extras) {
      const cur = untrack(() => this.status.get(id));
      if (cur === undefined) {
        this.setStatus(id, "loading");
        this.fetchExtra(id, fromVal, toVal, validator);
      } else if ((cur === "ready" || cur === "loading") && rangeChanged) {
        this.fetchExtra(id, fromVal, toVal, validator);
      }
    }
  }

  dispose(): void {
    this.disposed = true;
    this.gen++;
    for (const id of this.retryTimers.keys()) this.clearErrorRetry(id);
    for (const controller of this.inFlight.values()) controller.abort();
    this.inFlight.clear();
    this.requestSeq.clear();
    this.warmRetries.clear();
    this.stopWorkerStatus?.();
    this.stopWorkerStatus = null;
  }
}

export function createStackedTranslations(opts: CreateStackedTranslationsOptions): StackedController {
  return new StackedTranslationsRunner(opts);
}

export function stackedFor(state: StackedControllerState, key: VerseKey): readonly StackedTranslation[] {
  const list = state.byVerse.get(key);
  if (!list || list.length === 0) return [];
  const ord = state.order;
  return list.filter((t) => ord.includes(t.sourceId)).sort((a, b) => ord.indexOf(a.sourceId) - ord.indexOf(b.sourceId));
}

export function loadingFor(state: StackedControllerState, _key: VerseKey): readonly string[] {
  void _key;
  return state.order.filter((id) => state.status.get(id) === "loading");
}

export function erroredFor(state: StackedControllerState, key: VerseKey): readonly string[] {
  const withText = new Set((state.byVerse.get(key) ?? []).map((t) => t.sourceId));
  return state.order.filter((id) => state.status.get(id) === "error" && !withText.has(id));
}
