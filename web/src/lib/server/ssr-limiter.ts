export interface SsrLimitConfig {
  readonly perIp: number | null;
  readonly perSharedIp: number | null;
  readonly sharedIpPrefixes: readonly string[];
  readonly global: number | null;
}

const WINDOW_MS = 60_000;
const MAX_TRACKED_KEYS = 10_000;
const LOGGED_IN_COOKIE = /(?:^|;\s*)ruxlog\.auth=1(?:;|$)/u;
const SESSION_COOKIE = /(?:^|;\s*)ruxlog\.sid=[^;]+/u;

function parseLimit(raw: string | undefined, name: string): number | null {
  if (raw === undefined || raw.trim() === "") return null;
  const value = raw.trim();
  if (!/^\d+$/u.test(value) || Number(value) < 1) {
    throw new Error(`[ssr-limiter] invalid ${name}: ${raw}`);
  }
  return Number(value);
}

export function parseSsrLimitConfig(env: Readonly<Record<string, string | undefined>>): SsrLimitConfig {
  return {
    perIp: parseLimit(env.WEB_SSR_IP_PER_MINUTE, "WEB_SSR_IP_PER_MINUTE"),
    perSharedIp: parseLimit(env.WEB_SSR_SHARED_IP_PER_MINUTE, "WEB_SSR_SHARED_IP_PER_MINUTE"),
    sharedIpPrefixes: (env.WEB_SSR_SHARED_IP_PREFIXES ?? "")
      .split(",")
      .map((prefix) => prefix.trim())
      .filter((prefix) => prefix !== ""),
    global: parseLimit(env.WEB_SSR_GLOBAL_PER_MINUTE, "WEB_SSR_GLOBAL_PER_MINUTE"),
  };
}

export function isTranslatedReaderPath(pathname: string): boolean {
  const path = pathname.replace(/^\/ar(?=\/)/u, "");
  return path.startsWith("/t/") || /^\/[^/]+\/t\//u.test(path);
}

export function isHealthPath(pathname: string): boolean {
  return pathname === "/healthz" || pathname.endsWith("/health") || pathname.endsWith("/health/ready");
}

export function hasLoggedInMarker(cookieHeader: string | null): boolean {
  if (cookieHeader === null) return false;
  return LOGGED_IN_COOKIE.test(cookieHeader) && SESSION_COOKIE.test(cookieHeader);
}

export interface LimitDecision {
  readonly retryAfterSecs: number;
}

export class FixedWindowCounter {
  readonly #windows = new Map<string, { start: number; count: number }>();

  hit(key: string, max: number, now: number): LimitDecision | null {
    const current = this.#windows.get(key);
    if (current === undefined || now - current.start >= WINDOW_MS) {
      this.#windows.delete(key);
      if (this.#windows.size >= MAX_TRACKED_KEYS) this.#evictOldest();
      this.#windows.set(key, { start: now, count: 1 });
      return null;
    }
    if (current.count >= max) {
      return { retryAfterSecs: Math.max(1, Math.ceil((current.start + WINDOW_MS - now) / 1000)) };
    }
    current.count += 1;
    return null;
  }

  #evictOldest(): void {
    const oldest = this.#windows.keys().next();
    if (oldest.done !== true) this.#windows.delete(oldest.value);
  }
}

export class SsrMissLimiter {
  readonly #config: SsrLimitConfig;
  readonly #global = new FixedWindowCounter();
  readonly #perClient = new FixedWindowCounter();
  readonly #now: () => number;

  constructor(config: SsrLimitConfig, now: () => number = Date.now) {
    this.#config = config;
    this.#now = now;
  }

  isShared(ip: string): boolean {
    return this.#config.sharedIpPrefixes.some((prefix) => ip.startsWith(prefix));
  }

  check(ip: string, loggedIn: boolean): LimitDecision | null {
    const now = this.#now();
    if (this.#config.global !== null) {
      const blocked = this.#global.hit("global", this.#config.global, now);
      if (blocked !== null) return blocked;
    }
    if (loggedIn) return null;
    const shared = this.isShared(ip);
    const max = shared ? this.#config.perSharedIp : this.#config.perIp;
    if (max === null) return null;
    return this.#perClient.hit(`${shared ? "shared" : "ip"}:${ip}`, max, now);
  }
}
