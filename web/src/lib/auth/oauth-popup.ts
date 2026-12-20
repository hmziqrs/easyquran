import { browser } from "$app/env";

export const OAUTH_POPUP_SOURCE = "eq:oauth-popup";

export const OAUTH_POPUP_NAME_PREFIX = "eq-oauth-";

export type OAuthPopupOutcome = "completed" | "failed" | "cancelled" | "blocked" | "unavailable" | "in_flight";

export interface OAuthPopupMessage {
  readonly source: typeof OAUTH_POPUP_SOURCE;
  readonly provider: string;
  readonly outcome: "success" | "failure";
}

interface OAuthPopupWire {
  readonly source?: string;
  readonly provider?: string;
  readonly outcome?: string;
}

export function isOAuthPopupMessage(data: unknown): data is OAuthPopupMessage {
  if (typeof data !== "object" || data === null) return false;
  const o = data as OAuthPopupWire;
  const outcomeOk = o.outcome === "success" || o.outcome === "failure";
  return o.source === OAUTH_POPUP_SOURCE && typeof o.provider === "string" && outcomeOk;
}

let popupNameSeq = 0;

export function oauthPopupName(provider: string): string {
  popupNameSeq += 1;
  return `${OAUTH_POPUP_NAME_PREFIX}${provider}-${Date.now().toString(36)}-${popupNameSeq}`;
}

export const OAUTH_POPUP_PENDING_KEY = "eq:oauth-popup-pending";

let pendingCount = 0;

export function markOAuthPopupPending(): boolean {
  if (!browser) return false;
  try {
    sessionStorage.setItem(OAUTH_POPUP_PENDING_KEY, "1");
  } catch {
    return false;
  }
  pendingCount += 1;
  return true;
}

export function clearOAuthPopupPending(): void {
  if (!browser) return;
  pendingCount = Math.max(0, pendingCount - 1);
  if (pendingCount > 0) return;
  try {
    sessionStorage.removeItem(OAUTH_POPUP_PENDING_KEY);
  } catch {}
}

export function notifyOAuthPopupOpener(provider: string, outcome: "success" | "failure"): boolean {
  if (!browser) return false;
  const opener: Window | null = window.opener;
  if (!opener) return false;
  let sameOrigin = false;
  try {
    sameOrigin = opener.location.origin === window.location.origin;
  } catch {
    return false;
  }
  if (!sameOrigin) return false;
  try {
    if (opener.sessionStorage.getItem(OAUTH_POPUP_PENDING_KEY) === null) return false;
  } catch {
    return false;
  }
  const message: OAuthPopupMessage = { source: OAUTH_POPUP_SOURCE, provider, outcome };
  opener.postMessage(message, window.location.origin);
  window.close();
  return true;
}

export interface OAuthPopupHandle {
  readonly closed: boolean;
  close(): void;
  focus?(): void;
  readonly location?: { href: string };
  navigate?(url: string): void;
}

export function navigateOAuthPopup(popup: OAuthPopupHandle, url: string): void {
  if (popup.navigate) {
    popup.navigate(url);
    return;
  }
  if (popup.location) popup.location.href = url;
}

export type OAuthPopupOpen = (url: string, name: string, features: string) => OAuthPopupHandle | null;

export function defaultPopupOpen(url: string, name: string, features: string): OAuthPopupHandle | null {
  if (!browser) return null;
  return window.open(url, name, features);
}

const POPUP_WIDTH = 480;
const POPUP_HEIGHT = 640;
const POPUP_POLL_MS = 400;
const POPUP_CLOSE_GRACE_MS = 250;
const POPUP_DEADLINE_MS = 5 * 60 * 1000;

export function oauthPopupFeatures(): string {
  if (!browser) return "";
  const outerWidth = Number.isFinite(window.outerWidth) ? window.outerWidth : POPUP_WIDTH;
  const outerHeight = Number.isFinite(window.outerHeight) ? window.outerHeight : POPUP_HEIGHT;
  const screenX = Number.isFinite(window.screenX) ? window.screenX : 0;
  const screenY = Number.isFinite(window.screenY) ? window.screenY : 0;
  const left = Math.max(0, Math.round(screenX + (outerWidth - POPUP_WIDTH) / 2));
  const top = Math.max(0, Math.round(screenY + (outerHeight - POPUP_HEIGHT) / 2));
  return `popup=yes,width=${POPUP_WIDTH},height=${POPUP_HEIGHT},left=${left},top=${top}`;
}

export interface AwaitOAuthPopupOptions {
  readonly provider: string;
  readonly url: string;
  readonly open?: OAuthPopupOpen;
  readonly popup?: OAuthPopupHandle;
  readonly features?: string;
  readonly pollMs?: number;
  readonly closeGraceMs?: number;
  readonly deadlineMs?: number;
}

export function awaitOAuthPopup(options: AwaitOAuthPopupOptions): Promise<OAuthPopupOutcome> {
  const popup =
    options.popup ??
    (options.open ?? defaultPopupOpen)(
      options.url,
      oauthPopupName(options.provider),
      options.features ?? oauthPopupFeatures(),
    );
  if (!popup) return Promise.resolve("blocked");

  return new Promise<OAuthPopupOutcome>((resolve) => {
    const pollMs = options.pollMs ?? POPUP_POLL_MS;
    const closeGraceMs = options.closeGraceMs ?? POPUP_CLOSE_GRACE_MS;
    const deadlineMs = options.deadlineMs ?? POPUP_DEADLINE_MS;
    let settled = false;
    let closeTimer: ReturnType<typeof setTimeout> | null = null;

    const settle = (outcome: OAuthPopupOutcome): void => {
      if (settled) return;
      settled = true;
      window.removeEventListener("message", onMessage);
      clearInterval(pollTimer);
      if (closeTimer !== null) clearTimeout(closeTimer);
      clearTimeout(deadlineTimer);
      resolve(outcome);
    };

    const onMessage = (event: MessageEvent): void => {
      if (event.origin !== window.location.origin) return;
      if (event.source !== popup) return;
      const data: unknown = event.data;
      if (!isOAuthPopupMessage(data)) return;
      if (data.provider !== options.provider) return;
      settle(data.outcome === "success" ? "completed" : "failed");
    };

    const pollTimer = setInterval(() => {
      if (settled || !popup.closed) return;
      closeTimer ??= setTimeout(() => settle("cancelled"), closeGraceMs);
    }, pollMs);

    const deadlineTimer = setTimeout(() => {
      try {
        popup.close();
      } catch {}
      settle("unavailable");
    }, deadlineMs);

    window.addEventListener("message", onMessage);
    popup.focus?.();
  });
}
