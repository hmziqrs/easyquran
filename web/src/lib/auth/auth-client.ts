import { PUBLIC_API_BASE_URL } from "$app/env/public";

const DEFAULT_BASE = "/api";
const AUTH_API_BASE = (PUBLIC_API_BASE_URL ?? "").replace(/\/+$/, "") || DEFAULT_BASE;
const CSRF_HEADER = "csrf-token";
const ROTATED_HEADER = "x-eq-session-rotated";
const DEFAULT_TIMEOUT_MS = 12_000;

export interface UserProfile {
  id: number;
  name: string;
  email: string;
  avatar_id: number | null;
  is_verified: boolean;
  is_minor?: boolean;
  age_declared?: boolean;
  role: string;
  two_fa_enabled: boolean;
  oauth_provider: string | null;
}

export interface AuthErrorEnvelope {
  type?: string;
  status?: number;
  message?: string;
  context?: unknown;
  retry_after?: number;
  request_id?: string;
}

export type SessionProbeResult =
  | { readonly kind: "authenticated"; readonly user: UserProfile }
  | { readonly kind: "anonymous" }
  | { readonly kind: "unknown"; readonly status?: number };

export interface AuthRequestResult<T> {
  readonly ok: boolean;
  readonly status: number;
  readonly data: T | null;
  readonly error: AuthErrorEnvelope | null;
  readonly rotated: boolean;
  readonly retryAfter?: number;
}

export class AuthTransportError extends Error {
  readonly status?: number;
  constructor(message = "auth network error", status?: number) {
    super(message);
    this.name = "AuthTransportError";
    this.status = status;
  }
}

type UnsafeMethod = "POST" | "PUT" | "PATCH" | "DELETE";

interface RequestHeaders {
  [key: string]: string;
}

export interface UnsafeRequestInit {
  readonly method: UnsafeMethod;
  readonly body?: unknown;
  readonly headers?: Record<string, string>;
  readonly signal?: AbortSignal;
  readonly exempt?: boolean;
  readonly timeoutMs?: number;
}

export interface WireObject {
  [key: string]: JsonValue;
}

export type JsonValue = string | number | boolean | null | JsonValue[] | WireObject;

export function isString(value: JsonValue | undefined): value is string {
  return typeof value === "string";
}

export function isNumber(value: JsonValue | undefined): value is number {
  return typeof value === "number";
}

function isBoolean(value: JsonValue | undefined): value is boolean {
  return typeof value === "boolean";
}

export function isWireObject(value: unknown): value is WireObject {
  return typeof value === "object" && value !== null;
}

export function decodeUserProfile(raw: unknown): UserProfile | null {
  if (!isWireObject(raw)) return null;
  const o = raw;
  if (!isNumber(o.id)) return null;
  if (!isString(o.email)) return null;
  return {
    id: o.id,
    name: isString(o.name) ? o.name : "",
    email: o.email,
    avatar_id: isNumber(o.avatar_id) ? o.avatar_id : null,
    is_verified: isBoolean(o.is_verified) ? o.is_verified : false,
    is_minor: o.is_minor === true,
    age_declared: isString(o.age_declared_at),
    role: isString(o.role) ? o.role : "user",
    two_fa_enabled: isBoolean(o.two_fa_enabled) ? o.two_fa_enabled : false,
    oauth_provider: isString(o.oauth_provider) ? o.oauth_provider : null,
  };
}

export function decodeErrorEnvelope(raw: unknown): AuthErrorEnvelope | null {
  if (!isWireObject(raw)) return null;
  const o = !isString(raw.type) && isWireObject(raw.error) ? raw.error : raw;
  const out: AuthErrorEnvelope = {};
  if (isString(o.type)) out.type = o.type;
  if (!out.type && isString(o.code)) out.type = o.code;
  if (isNumber(o.status)) out.status = o.status;
  if (isString(o.message)) out.message = o.message;
  if (o.context !== undefined && o.context !== null) out.context = o.context;
  if (isNumber(o.retry_after)) out.retry_after = o.retry_after;
  if (isString(o.request_id)) out.request_id = o.request_id;
  return out;
}

interface RequestOpts {
  readonly body?: unknown;
  readonly headers?: Record<string, string>;
  readonly signal?: AbortSignal;
  readonly timeoutMs?: number;
}

async function readBody<T>(res: Response): Promise<T | null> {
  const text = await res.text();
  if (!text) return null;
  try {
    return JSON.parse(text) as T;
  } catch {
    return null;
  }
}

export class AuthClient {
  readonly apiBase: string = AUTH_API_BASE;
  #csrfToken: string | null = null;
  #bootstrapPromise: Promise<void> | null = null;
  #refreshing = false;

  getCsrfToken(): string | null {
    return this.#csrfToken;
  }

  clearCsrf(): void {
    this.#csrfToken = null;
    this.#bootstrapPromise = null;
  }

  #url(path: string): string {
    return `${this.apiBase}${path}`;
  }

  #buildHeadersAndBody(
    method: string,
    opts: RequestOpts,
  ): {
    headers: RequestHeaders;
    body: BodyInit | undefined;
    sentCsrf: boolean;
  } {
    const headers: RequestHeaders = {
      accept: "application/json",
      ...opts.headers,
    };
    const isUnsafe = method !== "GET" && method !== "HEAD";
    const sentCsrf = isUnsafe && this.#csrfToken !== null;
    if (isUnsafe && this.#csrfToken) {
      headers[CSRF_HEADER] = this.#csrfToken;
    }
    let body: BodyInit | undefined;
    if (opts.body !== undefined) {
      headers["content-type"] = "application/json";
      body = JSON.stringify(opts.body);
    }
    return { headers, body, sentCsrf };
  }

  async #exchange<T>(url: string, init: RequestInit, opts: RequestOpts): Promise<{ res: Response; raw: T | null }> {
    const external = opts.signal;
    const ctrl = new AbortController();
    const onAbort = (): void => ctrl.abort();
    if (external) {
      if (external.aborted) ctrl.abort();
      else external.addEventListener("abort", onAbort, { once: true });
    }
    const timer = setTimeout(() => ctrl.abort(), opts.timeoutMs ?? DEFAULT_TIMEOUT_MS);
    try {
      const res = await fetch(url, { ...init, signal: ctrl.signal, credentials: "include" });
      return { res, raw: await readBody<T>(res) };
    } catch {
      throw new AuthTransportError();
    } finally {
      clearTimeout(timer);
      if (external) external.removeEventListener("abort", onAbort);
    }
  }

  async #request<T>(
    method: string,
    path: string,
    opts: RequestOpts = {},
    allowCsrfRetry = true,
  ): Promise<AuthRequestResult<T>> {
    const { headers, body, sentCsrf } = this.#buildHeadersAndBody(method, opts);
    const { res, raw } = await this.#exchange<T>(this.#url(path), { method, headers, body }, opts);
    const status = res.status;
    const rotated = res.headers.get(ROTATED_HEADER) === "1";
    if (!res.ok) {
      const error = decodeErrorEnvelope(raw);
      if (allowCsrfRetry && sentCsrf && status === 401 && error?.type === "AUTH_009") {
        const retried = await this.#retryAfterCsrfRefresh<T>(method, path, opts);
        if (retried !== null) return retried;
      }
      const retryAfter = Number.parseInt(res.headers.get("retry-after") ?? "", 10);
      return Number.isFinite(retryAfter)
        ? { ok: false, status, data: null, error, rotated, retryAfter }
        : { ok: false, status, data: null, error, rotated };
    }
    if (rotated && !this.#refreshing) {
      this.#refreshing = true;
      try {
        this.#csrfToken = await this.fetchCsrf();
      } catch {
        this.#csrfToken = null;
      } finally {
        this.#refreshing = false;
      }
    }
    return { ok: true, status, data: raw, error: null, rotated };
  }

  async #retryAfterCsrfRefresh<T>(
    method: string,
    path: string,
    opts: RequestOpts,
  ): Promise<AuthRequestResult<T> | null> {
    this.clearCsrf();
    try {
      this.#csrfToken = await this.fetchCsrf(opts.signal);
    } catch {
      return null;
    }
    try {
      return await this.#request<T>(method, path, opts, false);
    } catch {
      return null;
    }
  }

  async fetchCsrf(signal?: AbortSignal): Promise<string> {
    const res = await this.#request<WireObject>("POST", "/csrf/v1/generate", { signal }, false);
    if (!res.ok) throw new AuthTransportError("csrf generate failed", res.status);
    const raw = res.data;
    const token = raw && isString(raw.token) ? raw.token : null;
    if (!token) throw new AuthTransportError("csrf generate returned no token", res.status);
    return token;
  }

  ensureAnonymousSession(): Promise<void> {
    if (this.#csrfToken) return Promise.resolve();
    if (this.#bootstrapPromise) return this.#bootstrapPromise;
    this.#bootstrapPromise = (async () => {
      try {
        this.#csrfToken = await this.fetchCsrf();
      } finally {
        this.#bootstrapPromise = null;
      }
    })();
    return this.#bootstrapPromise;
  }

  async refreshCsrf(): Promise<void> {
    this.#csrfToken = await this.fetchCsrf();
  }

  async unsafeRequest<T>(path: string, init: UnsafeRequestInit): Promise<AuthRequestResult<T>> {
    if (!init.exempt) await this.ensureAnonymousSession();
    return this.#request<T>(init.method, path, init);
  }

  get<T>(path: string, opts: { signal?: AbortSignal; timeoutMs?: number } = {}): Promise<AuthRequestResult<T>> {
    return this.#request<T>("GET", path, opts);
  }

  async getUser(signal?: AbortSignal): Promise<SessionProbeResult> {
    let res: AuthRequestResult<UserProfile>;
    try {
      res = await this.#request<UserProfile>("GET", "/user/v1/get", { signal });
    } catch {
      return { kind: "unknown" };
    }
    if (res.ok) {
      const user = decodeUserProfile(res.data);
      if (user) return { kind: "authenticated", user };
      return { kind: "unknown", status: res.status };
    }
    if (res.status === 401 || res.status === 403) return { kind: "anonymous" };
    return { kind: "unknown", status: res.status };
  }
}

export function createAuthClient(): AuthClient {
  return new AuthClient();
}

export const authClient: AuthClient = createAuthClient();
