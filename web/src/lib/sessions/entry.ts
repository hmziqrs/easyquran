import { parseVerseKey } from "#lib/quran/verse-key.js";
import { asLiteral } from "#lib/storage/index.js";

import { SESSION_ORIGINS, isScope, type SessionOrigin } from "./schema";

export type EntryOrigin = SessionOrigin | "resume";

export interface EntryIntent {
  readonly origin: EntryOrigin;
  readonly ref?: string | null;
  readonly scope?: string | null;
  readonly boundEnd?: string | null;
  readonly exact?: boolean;
  readonly threadId?: string;
}

const INTENT_TTL_MS = 15_000;

let pending: (EntryIntent & { readonly at: number }) | null = null;
let leftReader = false;

export function markEntry(intent: EntryIntent): void {
  pending = { ...intent, at: Date.now() };
}

export function consumeEntry(nowMs: number = Date.now()): EntryIntent | null {
  const intent = pending;
  pending = null;
  if (intent === null || nowMs - intent.at > INTENT_TTL_MS) return null;
  return intent;
}

export function noteLeaving(fromReader: boolean): void {
  leftReader = fromReader;
}

export function cameFromReader(): boolean {
  return leftReader;
}

export interface EntryLinkAttrs {
  "data-session-origin": string;
  "data-session-ref"?: string;
  "data-session-scope"?: string;
  "data-session-bound"?: string;
  "data-session-exact"?: "true";
}

export function entryAttrs(intent: Omit<EntryIntent, "threadId">): EntryLinkAttrs {
  const attrs: EntryLinkAttrs = { "data-session-origin": intent.origin };
  if (intent.ref) attrs["data-session-ref"] = intent.ref;
  if (intent.scope) attrs["data-session-scope"] = intent.scope;
  if (intent.boundEnd) attrs["data-session-bound"] = intent.boundEnd;
  if (intent.exact === true) attrs["data-session-exact"] = "true";
  return attrs;
}

export function intentFromElement(el: HTMLElement): EntryIntent | null {
  const origin = asLiteral<SessionOrigin>(el.dataset.sessionOrigin, SESSION_ORIGINS);
  if (origin === undefined) return null;
  const scope = el.dataset.sessionScope ?? null;
  const bound = el.dataset.sessionBound ?? null;
  return {
    origin,
    ref: el.dataset.sessionRef ?? null,
    scope: scope !== null && isScope(scope) ? scope : null,
    boundEnd: bound !== null && parseVerseKey(bound) !== null ? bound : null,
    exact: el.dataset.sessionExact === "true",
  };
}

export function installEntryTagging(): () => void {
  const onClick = (event: MouseEvent): void => {
    if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) {
      return;
    }
    const target = event.target;
    if (!(target instanceof Element)) return;
    const link = target.closest<HTMLElement>("[data-session-origin]");
    if (link === null) return;
    const intent = intentFromElement(link);
    if (intent !== null) markEntry(intent);
  };
  document.addEventListener("click", onClick, true);
  return () => document.removeEventListener("click", onClick, true);
}

const READER_ROUTE_RE = /\/(?:\[surah\]|page\/\[n\]|juz\/\[n\]|hizb\/\[n\]|azkar\/\[slug\])(?:\/|$)/u;

export function isReaderRouteId(routeId: string | null | undefined): boolean {
  return routeId !== null && routeId !== undefined && READER_ROUTE_RE.test(routeId);
}
