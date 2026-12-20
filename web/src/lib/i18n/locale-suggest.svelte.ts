import { authModal } from "#lib/auth/auth-modal.svelte.js";
import { track } from "#lib/firebase/analytics.js";
import { SUPPORTED_UI_LOCALES, isUiLocale, type UiLocale } from "#lib/i18n/locales.js";
import { publicHref } from "#lib/i18n/public-href.js";
import { isReaderSurfacePath } from "#lib/i18n/reader.js";
import { deLocalizeHref, extractLocaleFromNavigator, localizeHref } from "#lib/paraglide/runtime.js";
import { asLiteral, asObject, isFutureSchema, onStorageKey, readJSON, writeJSON } from "#lib/storage/index.js";
import { commandPalette } from "#lib/stores/command-palette.svelte.js";

export const LOCALE_SUGGEST_STORAGE_KEY = "easyquran.localeSuggest";

const SCHEMA_VERSION = 1;
const RESOLVED_VALUES = ["accepted", "dismissed"] as const;

export type LocaleSuggestResolution = (typeof RESOLVED_VALUES)[number];
export type LocaleSuggestDismissReason = "escape" | "overlay" | "button" | "close_icon";
type ResolvedMap = Partial<Record<UiLocale, LocaleSuggestResolution>>;

const APP_CHROME_SEGMENTS = new Set(["search", "settings", "downloads", "bookmarks", "yours"]);

export function isLocaleSuggestSurface(pathname: string): boolean {
  if (pathname === "/" || pathname === "/ar" || pathname === "/ar/") return true;
  const delocalized = deLocalizeHref(pathname);
  if (APP_CHROME_SEGMENTS.has(delocalized.split("/")[1] ?? "")) return true;
  return isReaderSurfacePath(delocalized);
}

export function buildTargetHref(pathname: string, search: string, hash: string, target: UiLocale): string {
  const normalized = pathname === "/ar" ? "/ar/" : pathname;
  const localizedPath = localizeHref(deLocalizeHref(normalized), { locale: target });
  if (!localizedPath.startsWith("/") || localizedPath.startsWith("//")) return "";
  const href = `${publicHref(localizedPath as `/${string}`)}${search}${hash}`;
  if (href === `${normalized}${search}${hash}`) return "";
  return href;
}

export function decodeResolved(raw: unknown) {
  const out: ResolvedMap = {};
  if (isFutureSchema(raw, SCHEMA_VERSION)) return out;
  const resolved = asObject(asObject(raw)?.resolved);
  if (!resolved) return out;
  for (const locale of SUPPORTED_UI_LOCALES) {
    const value = asLiteral(resolved[locale], RESOLVED_VALUES);
    if (value !== undefined) out[locale] = value;
  }
  return out;
}

export class LocaleSuggestStore {
  open = $state(false);
  target = $state<UiLocale | null>(null);
  current = $state<UiLocale>("en");
  href = $state("/");

  private resolved: ResolvedMap = {};
  private shownThisLoad = false;
  private retriesLeft = 1;
  private retryArmed = false;
  private acceptedThisOpen = false;
  private pendingReason: LocaleSuggestDismissReason | null = null;

  hydrate(): void {
    this.resolved = decodeResolved(readJSON(LOCALE_SUGGEST_STORAGE_KEY));
  }
  subscribeExternal(): () => void {
    return onStorageKey(LOCALE_SUGGEST_STORAGE_KEY, () => this.onExternalStorage());
  }

  private onExternalStorage(): void {
    const external = decodeResolved(readJSON(LOCALE_SUGGEST_STORAGE_KEY));
    this.resolved = { ...this.resolved, ...external };
    if (this.open && this.target !== null && external[this.target] !== undefined) this.forceClose();
  }

  evaluate(pathname: string, search = location.search, hash = location.hash): void {
    if (this.shownThisLoad) return;
    if (!isLocaleSuggestSurface(pathname)) return;
    const suggested = extractLocaleFromNavigator();
    const current = pathname === "/ar" || pathname.startsWith("/ar/") ? "ar" : "en";
    if (!isUiLocale(suggested) || suggested === current) return;
    if (this.resolved[suggested] !== undefined) return;
    const href = buildTargetHref(pathname, search, hash, suggested);
    if (href === "") return;
    if (authModal.open || commandPalette.open) {
      if (this.retriesLeft > 0) {
        this.retriesLeft -= 1;
        this.retryArmed = true;
      }
      return;
    }
    this.target = suggested;
    this.current = current;
    this.href = href;
    this.pendingReason = null;
    this.acceptedThisOpen = false;
    this.open = true;
    this.shownThisLoad = true;
    this.retryArmed = false;
    void track("locale_suggest_shown", { suggested_locale: suggested });
  }

  retryIfArmed(pathname: string): void {
    if (!this.retryArmed || this.shownThisLoad) return;
    this.retryArmed = false;
    this.evaluate(pathname);
  }

  forceClose(): void {
    if (!this.open) return;
    this.open = false;
    this.target = null;
    this.shownThisLoad = true;
  }

  noteCloseIntent(reason: LocaleSuggestDismissReason): void {
    this.pendingReason = reason;
  }

  onDialogOpenChange(open: boolean): void {
    if (open) {
      this.open = true;
      return;
    }
    this.dismiss(this.pendingReason ?? "close_icon");
  }

  accept(): void {
    const target = this.target;
    if (!this.open || target === null || this.acceptedThisOpen) return;
    this.acceptedThisOpen = true;
    this.resolve(target, "accepted");
    void track("locale_suggest_accepted", { suggested_locale: target });
  }

  dismiss(reason: LocaleSuggestDismissReason): void {
    const target = this.target;
    if (!this.open || target === null) return;
    this.resolve(target, "dismissed");
    void track("locale_suggest_dismissed", { suggested_locale: target, dismiss_reason: reason });
    this.open = false;
    this.target = null;
  }

  private resolve(locale: UiLocale, value: LocaleSuggestResolution): void {
    const next: ResolvedMap = {};
    for (const key of SUPPORTED_UI_LOCALES) {
      const existing = this.resolved[key];
      if (existing !== undefined) next[key] = existing;
    }
    next[locale] = value;
    this.resolved = next;
    writeJSON(LOCALE_SUGGEST_STORAGE_KEY, { v: SCHEMA_VERSION, resolved: next });
  }
}

export const localeSuggest = new LocaleSuggestStore();
