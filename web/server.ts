/// <reference types="node" />
import { createHash } from "node:crypto";
import { existsSync } from "node:fs";
import { readdir, readFile } from "node:fs/promises";
import { join, resolve, sep } from "node:path";

import {
  isReaderMdPath,
  mdSiblingPathFor,
  negotiateMarkdownPath,
  notAcceptableBody,
  varyWithAccept,
} from "./src/lib/accept-parse";
import { APPEAL_HEADERS, isAppealPath } from "./src/lib/appeal/route";
import { trustedClientIp } from "./src/lib/server/client-identity";
import { assertInternalQuranEnv } from "./src/lib/server/internal-quran-env";
import { OfflinePackBudget } from "./src/lib/server/offline-pack-budget";
import {
  hasLoggedInMarker,
  isHealthPath,
  isTranslatedReaderPath,
  parseSsrLimitConfig,
  SsrMissLimiter,
} from "./src/lib/server/ssr-limiter";

interface BunFile extends Blob {
  readonly lastModified: number;
}

interface BunFetchServer {
  readonly url: string;
  readonly pendingRequests: number;
  requestIP(request: Request): { address: string } | null;
  timeout(request: Request, seconds: number): void;
  stop(force?: boolean): Promise<void>;
}

interface BunServeOptions {
  hostname?: string;
  port?: number;
  idleTimeout?: number;
  maxRequestBodySize?: number;
  development?: boolean;
  fetch: (request: Request, server: BunFetchServer) => Response | Promise<Response>;
}

interface BunGlobal {
  readonly version: string;
  readonly semver: { order(a: string, b: string): number };
  readonly env: Record<string, string | undefined>;
  file(path: string): BunFile;
  serve(options: BunServeOptions): BunFetchServer;
  CryptoHasher: new (algorithm: "blake2b256") => {
    update(data: Uint8Array): void;
    digest(encoding: "hex"): string;
  };
}

declare global {
  var Bun: BunGlobal | undefined;
}

const bun = globalThis.Bun;

if (bun !== undefined && bun.semver.order(bun.version, "1.4.0") < 0) {
  throw new Error(`[server] requires Bun 1.4 or newer, but this is Bun ${bun.version}`);
}

interface KitServer {
  init(options: {
    env: Record<string, string | undefined>;
    read: (file: string) => ReadableStream<Uint8Array> | null;
  }): Promise<void>;
  respond(
    request: Request,
    options: {
      platform: { server: BunFetchServer };
      getClientAddress: () => string;
    },
  ): Promise<Response>;
}

type AssetKind = "client_asset" | "prerendered_page" | "prerendered_asset";

interface AssetMeta {
  readonly hash: string;
  readonly mtime: number;
  readonly br?: boolean;
  readonly gz?: boolean;
}

type HandoffAsset = readonly [kind: AssetKind, url: string, file: string, meta: AssetMeta];

interface Handoff {
  readonly server: KitServer;
  readonly dir: string;
  readonly app_dir: string;
  readonly base: string;
  readonly origin: string | undefined;
  readonly assets: readonly HandoffAsset[];
  readonly redirects: readonly (readonly [source: string, status: number, location: string])[];
  readonly server_assets: readonly (readonly [file: string])[];
}

interface StaticRoute {
  readonly kind: "file" | "redirect";
  readonly file?: string;
  readonly meta?: AssetMeta;
  readonly immutable?: boolean;
  readonly status?: number;
  readonly location?: string;
}

export function isMissingModule(error: Error): boolean {
  if (!("code" in error)) return false;
  return error.code === "ERR_MODULE_NOT_FOUND" || error.code === "MODULE_NOT_FOUND";
}

let handoff: Handoff | null = null;
try {
  const modulePath = "./build/adapter-bun.js";
  handoff = (await import(modulePath)) as Handoff;
} catch (cause: unknown) {
  if (!(cause instanceof Error) || !isMissingModule(cause)) throw cause;
}

const kitServer = handoff?.server ?? null;

const IMMUTABLE = "public, max-age=31536000, immutable";
const HSTS = "max-age=31536000; includeSubDomains";
const packPattern = /^\/offline\/pack\.[A-Za-z0-9_-]+\.json$/u;
const versionedIndopakFontPattern = /^\/fonts\/indopak-reader-compat-v[1-9]\d*\.(?:woff2|ttf)$/u;
const scriptPattern = /<script>([\s\S]*?)<\/script>/gu;

const prerenderedDir = handoff ? join(handoff.dir, "prerendered") : "build/prerendered";
const clientDir = handoff ? join(handoff.dir, "client") : "build/client";

function pageHashKeys(file: string): string[] {
  const path = `/${file}`;
  if (!path.endsWith("/index.html")) return [path.slice(0, -".html".length), path];
  const directory = path.slice(0, -"index.html".length);
  if (directory === "/") return [directory, path];
  return [directory, directory.slice(0, -1), path];
}

export async function scanPageScriptHashes(root: string = prerenderedDir): Promise<Map<string, string[]>> {
  const map = new Map<string, string[]>();
  const addFile = async (file: string): Promise<void> => {
    const html = await readFile(file, "utf8").catch(() => null);
    if (html === null) return;
    const hashes: string[] = [];
    for (const match of html.matchAll(scriptPattern)) {
      hashes.push(
        `'sha256-${createHash("sha256")
          .update(match[1] ?? "")
          .digest("base64")}'`,
      );
    }
    if (hashes.length === 0) return;
    const relative = file.slice(root.length).replace(/^\/+|\/+$/gu, "");
    for (const key of pageHashKeys(relative)) map.set(key, hashes);
  };
  const walk = async (directory: string): Promise<void> => {
    const entries = await readdir(directory, { withFileTypes: true }).catch(() => null);
    if (entries === null) return;
    for (const entry of entries) {
      const full = join(directory, entry.name);
      if (entry.isDirectory()) await walk(full);
      else if (entry.name.endsWith(".html")) await addFile(full);
    }
  };
  await walk(root);
  return map;
}

const pageScriptHashes = await scanPageScriptHashes();

function apiOrigin(): string {
  const base = (process.env.PUBLIC_QURAN_API_BASE ?? "").replace(/\/+$/, "");
  return base ? `${base}/` : "";
}

function buildCsp(scriptTokens: readonly string[]): string {
  const connectSrc = [
    "'self'",
    "https://*.firebaseio.com",
    "wss://*.firebaseio.com",
    "https://firestore.googleapis.com",
    "https://firebase.googleapis.com",
    "https://firebaseinstallations.googleapis.com",
    "https://firebaseremoteconfig.googleapis.com",
    "https://firebaselogging.googleapis.com",
    "https://firebaselogging-pa.googleapis.com",
    "https://fcmregistrations.googleapis.com",
    "https://play.google.com",
    "https://www.google-analytics.com",
    "https://www.google.com",
  ];
  const api = apiOrigin();
  if (api) connectSrc.push(api);
  const scriptSrc = [
    "'self'",
    "'wasm-unsafe-eval'",
    ...scriptTokens,
    "https://www.gstatic.com",
    "https://www.googletagmanager.com",
  ];
  return [
    "default-src 'self'",
    `script-src ${scriptSrc.join(" ")}`,
    `connect-src ${connectSrc.join(" ")}`,
    "media-src 'self' blob: https://verses.quran.foundation https://mirrors.quranicaudio.com",
    "worker-src 'self' blob:",
    "img-src 'self' data: https:",
    "style-src 'self' 'unsafe-inline'",
    "object-src 'none'",
    "base-uri 'self'",
    "frame-ancestors 'none'",
  ].join("; ");
}

function appendHeaderToken(response: Response, name: string, token: string): void {
  const existing = response.headers.get(name);
  if (existing !== null && existing.includes(token)) return;
  response.headers.append(name, token);
}

// why: 1xx, 204, and 304 responses merge headers into the cached 200 entry, so a hashless CSP would clobber the cached policy.
function hasBody(statusCode: number): boolean {
  if (statusCode < 200) return false;
  if (statusCode === 204 || statusCode === 304) return false;
  return true;
}

function resolveCacheControl(pathname: string, status: number): string {
  if (status >= 500) return "no-store";
  if (
    pathname.startsWith("/_app/immutable/") ||
    pathname.startsWith("/_quran/tanzil/") ||
    packPattern.test(pathname) ||
    ((status === 200 || status === 304) && versionedIndopakFontPattern.test(pathname))
  ) {
    return IMMUTABLE;
  }
  if (pathname === "/og.png" || pathname.startsWith("/og/")) {
    return "public, max-age=86400, stale-while-revalidate=604800";
  }
  return "no-cache";
}

function shouldVaryAccept(pathname: string, mdPath: string | null, status: number): boolean {
  return mdPath !== null || pathname.endsWith(".md") || pathname.endsWith(".txt") || status === 404;
}

function applyCspIfMissing(
  response: Response,
  pathname: string,
  contentType: string | null,
  isHtml: boolean,
  pageHashes: ReadonlyMap<string, readonly string[]>,
): void {
  if (!hasBody(response.status) || contentType === null) return;
  if (response.headers.get("content-security-policy") !== null) return;
  const hashes = isHtml ? pageHashes.get(pathname) : undefined;
  response.headers.set("Content-Security-Policy", buildCsp(hashes ?? []));
}

export function applyHeaders(
  response: Response,
  pathname: string,
  pageHashes: ReadonlyMap<string, readonly string[]> = pageScriptHashes,
): void {
  const setIfAbsent = (name: string, value: string): void => {
    if (response.headers.get(name) === null) response.headers.set(name, value);
  };
  setIfAbsent("X-Content-Type-Options", "nosniff");
  setIfAbsent("Referrer-Policy", "strict-origin-when-cross-origin");
  setIfAbsent("Permissions-Policy", "camera=(), microphone=(self), geolocation=()");
  setIfAbsent("Strict-Transport-Security", HSTS);
  const contentType = response.headers.get("content-type");
  const isHtml = contentType !== null && contentType.includes("text/html");
  applyCspIfMissing(response, pathname, contentType, isHtml, pageHashes);
  const mdPath = mdSiblingPathFor(pathname);
  if (isHtml && mdPath !== null) {
    appendHeaderToken(response, "Link", `<${mdPath}>; rel="alternate"; type="text/markdown"`);
  }
  setIfAbsent("Cache-Control", resolveCacheControl(pathname, response.status));
  if (pathname.endsWith(".md") || pathname.endsWith(".txt")) {
    setIfAbsent("X-Robots-Tag", "noindex, follow");
  }
  if (isAppealPath(pathname)) {
    for (const [name, value] of Object.entries(APPEAL_HEADERS)) {
      response.headers.set(name, value);
    }
  }
  if (shouldVaryAccept(pathname, mdPath, response.status)) {
    response.headers.set("Vary", varyWithAccept(response.headers.get("vary")));
  }
}

const CONTENT_ENCODING = { br: "br", gz: "gzip" } as const;

const lateMetaCache = new Map<string, AssetMeta>();

function isDotfile(url: string): boolean {
  return url
    .split("/")
    .some((segment, index) => segment.startsWith(".") && !(index === 0 && segment === ".well-known"));
}

function isFresh(request: Request, etag: string, mtime: number): boolean {
  const header = request.headers.get("if-none-match");
  if (header !== null) {
    return header.split(",").some((value) => ["*", etag].includes(value.trim().replace(/^W\//u, "")));
  }
  const since = Date.parse(request.headers.get("if-modified-since") ?? "");
  return Number.isFinite(since) && Math.trunc(mtime / 1000) <= Math.trunc(since / 1000);
}

function negotiateEncoding(accept: string | null, meta: AssetMeta): "br" | "gz" | null {
  if (accept === null || (!meta.br && !meta.gz)) return null;
  const accepted = new Set<string>();
  for (const part of accept.split(",")) {
    const pieces = part.trim().toLowerCase().split(";");
    const params = pieces.slice(1).map((param) => param.trim());
    if (params.some((param) => /^q=0(\.0*)?$/u.test(param))) continue;
    accepted.add((pieces[0] ?? "").trim());
  }
  if (meta.br && (accepted.has("br") || accepted.has("*"))) return "br";
  if (meta.gz && (accepted.has("gzip") || accepted.has("*"))) return "gz";
  return null;
}

function registerClientAsset(put: (key: string, route: StaticRoute) => void, url: string, route: StaticRoute): void {
  put(`/${url}`, route);
  if (url.endsWith("/index.html") || url === "index.html") {
    const directory = `/${url.slice(0, -"index.html".length)}`;
    put(directory, route);
    if (directory !== "/") put(directory.replace(/\/$/u, ""), route);
    return;
  }
  if (url.endsWith(".html")) {
    put(`/${url.slice(0, -".html".length)}`, route);
  }
}

function staticRouteMap(h: Handoff): Map<string, StaticRoute> {
  const map = new Map<string, StaticRoute>();
  const put = (key: string, route: StaticRoute): void => {
    if (!map.has(key)) map.set(key, route);
  };
  for (const [kind, url, file, meta] of h.assets) {
    const onDisk = join(h.dir, kind === "client_asset" ? "client" : "prerendered", file);
    if (kind === "client_asset") {
      const immutable = url.startsWith(`${h.app_dir}/immutable/`);
      registerClientAsset(put, url, { kind: "file", file: onDisk, meta, immutable });
    } else if (kind === "prerendered_page") {
      put(url, { kind: "file", file: onDisk, meta });
      const inverted = url.endsWith("/") ? url.slice(0, -1) : `${url}/`;
      if (inverted && inverted !== "/") {
        put(inverted, { kind: "redirect", status: 308, location: url });
      }
    } else {
      put(`/${file}`, { kind: "file", file: onDisk, meta });
    }
  }
  for (const [source, status, location] of h.redirects) {
    put(source, { kind: "redirect", status, location });
  }
  return map;
}

const staticRoutes = handoff ? staticRouteMap(handoff) : new Map<string, StaticRoute>();

function needsPathEncoding(codePoint: number): boolean {
  if (codePoint <= 0x1f || codePoint >= 0x7f) return true;
  return ' "#<>?`{}%\\'.includes(String.fromCodePoint(codePoint));
}

function encodePathname(pathname: string): string {
  let out = "";
  for (const char of pathname) {
    const codePoint = char.codePointAt(0);
    out += codePoint !== undefined && needsPathEncoding(codePoint) ? encodeURIComponent(char) : char;
  }
  return out;
}

async function lateAssetMeta(file: string): Promise<AssetMeta | null> {
  if (bun === undefined) return null;
  const cached = lateMetaCache.get(file);
  if (cached !== undefined) return cached;
  if (!existsSync(file)) return null;
  const hasher = new bun.CryptoHasher("blake2b256");
  const reader = bun.file(file).stream().getReader();
  for (;;) {
    const { done, value } = await reader.read();
    if (done || value === undefined) break;
    hasher.update(value);
  }
  const meta: AssetMeta = {
    hash: hasher.digest("hex").slice(0, 16),
    mtime: bun.file(file).lastModified || 0,
    br: existsSync(`${file}.br`),
    gz: existsSync(`${file}.gz`),
  };
  lateMetaCache.set(file, meta);
  return meta;
}

function isSafeClientCandidate(candidate: string): boolean {
  if (candidate.includes("..")) return false;
  if (isDotfile(candidate.replace(/^\/+/u, ""))) return false;
  const root = resolve(clientDir);
  return resolve(root, `.${candidate}`).startsWith(`${root}${sep}`);
}

function serveFile(request: Request, file: string, meta: AssetMeta, immutable: boolean): Response {
  if (bun === undefined) throw new Error("[server] static file serving requires the bun runtime");
  // why: Bun serves Range requests from the identity body, so compressed variants are skipped.
  const encoding =
    request.headers.get("range") === null ? negotiateEncoding(request.headers.get("accept-encoding"), meta) : null;
  const etag = encoding === null ? `"${meta.hash}"` : `"${meta.hash}-${encoding}"`;
  const headers = new Headers({
    "content-type": bun.file(file).type,
    etag,
    "last-modified": new Date(meta.mtime).toUTCString(),
  });
  if (immutable) headers.set("cache-control", IMMUTABLE);
  if (meta.br || meta.gz) headers.set("vary", "accept-encoding");
  if (isFresh(request, etag, meta.mtime)) return new Response(null, { status: 304, headers });
  if (encoding !== null) {
    headers.set("content-encoding", CONTENT_ENCODING[encoding]);
    return new Response(bun.file(`${file}.${encoding}`), { status: 200, headers });
  }
  const body = request.method === "HEAD" ? null : bun.file(file);
  return new Response(body, { status: 200, headers });
}

function staticResponse(request: Request, key: string, decodedPath: string): Response | null {
  if (!isStaticMethod(request.method)) return null;
  const route = staticRoutes.get(key);
  if (route === undefined) return null;
  let response: Response | null = null;
  if (route.kind === "redirect" && route.status !== undefined && route.location !== undefined) {
    const search = new URL(request.url).search;
    response = new Response(null, {
      status: route.status,
      headers: { location: `${encodePathname(route.location)}${search}` },
    });
  } else if (route.kind === "file" && route.file !== undefined && route.meta !== undefined) {
    response = serveFile(request, route.file, route.meta, route.immutable === true);
  }
  if (response === null) return null;
  applyHeaders(response, decodedPath);
  return response;
}

export function isStaticMethod(method: string): boolean {
  return method === "GET" || method === "HEAD";
}

async function lateStaticResponse(request: Request, pathname: string): Promise<Response | null> {
  if (bun === undefined || kitServer === null) return null;
  if (!isStaticMethod(request.method)) return null;
  if (!pathname.startsWith("/offline/")) return null;
  if (!isSafeClientCandidate(pathname)) return null;
  const file = join(clientDir, pathname);
  const meta = await lateAssetMeta(file);
  if (meta === null) return null;
  const response = serveFile(request, file, meta, packPattern.test(pathname));
  applyHeaders(response, pathname);
  return response;
}

export const DYNAMIC_PUBLIC_ENV_VARS: readonly string[] = [
  "PUBLIC_API_BASE_URL",
  "PUBLIC_QURAN_API_BASE",
  "PUBLIC_ENV",
  "PUBLIC_FCM_VAPID_KEY",
  "PUBLIC_TURNSTILE_SITE_KEY",
];

// why: U+2028/U+2029 are escaped for pre-ES2019 JS string literal parsers.
export function buildEnvModule(
  names: readonly string[],
  source: Readonly<Record<string, string | undefined>> = process.env,
): string {
  const values: Record<string, string> = {};
  for (const name of names) values[name] = source[name] ?? "";
  const payload = JSON.stringify(values).replace(/[\u2028\u2029]/gu, (char) =>
    char === "\u2028" ? "\\u2028" : "\\u2029",
  );
  return `export const env=${payload}`;
}

function envModulePath(): string {
  if (handoff === null) return "/_app/env.js";
  return `${handoff.base.replace(/\/+$/u, "")}/${handoff.app_dir}/env.js`;
}

export function envModuleResponse(request: Request, pathname: string): Response | null {
  if (!isStaticMethod(request.method)) return null;
  if (pathname !== envModulePath()) return null;
  const body = request.method === "HEAD" ? null : buildEnvModule(DYNAMIC_PUBLIC_ENV_VARS);
  const response = new Response(body, {
    headers: {
      "content-type": "application/javascript",
      "cache-control": "no-cache",
    },
  });
  applyHeaders(response, pathname);
  return response;
}

const protocolHeader = (process.env.PROTOCOL_HEADER ?? "").toLowerCase();
const hostHeader = (process.env.HOST_HEADER ?? "").toLowerCase();
const portHeader = (process.env.PORT_HEADER ?? "").toLowerCase();
const addressHeader = (process.env.ADDRESS_HEADER ?? "").toLowerCase();
const xffDepth = Number(process.env.XFF_DEPTH ?? 1);

function headerOrNull(request: Request, name: string): string | null {
  return name !== "" ? request.headers.get(name) : null;
}

function getOrigin(request: Request, url: URL): string {
  const protocolHeaderValue = headerOrNull(request, protocolHeader);
  const protocol = decodeURIComponent(
    protocolHeaderValue !== null && protocolHeaderValue !== "" ? protocolHeaderValue : "https",
  );
  if (!/^https?$/iu.test(protocol)) {
    throw new Error(`The ${protocolHeader} header specified ${protocol} which is an invalid protocol scheme.`);
  }
  const hostHeaderValue = headerOrNull(request, hostHeader);
  const host =
    hostHeaderValue !== null && hostHeaderValue !== "" ? hostHeaderValue : (request.headers.get("host") ?? url.host);
  if (host === null || host === "") {
    throw new Error(`Could not determine host from the ${hostHeader || "host"} header`);
  }
  const port = portHeader !== "" ? request.headers.get(portHeader) : null;
  if (port !== null && Number.isNaN(Number(port))) {
    throw new Error(`The ${portHeader} header specified ${port} which is not a port number.`);
  }
  return new URL(`${protocol}://${host}${port !== null ? `:${port}` : ""}`).origin;
}

function normalizeRequest(request: Request): Request | null {
  try {
    const url = new URL(request.url);
    const requestOrigin = handoff?.origin ?? getOrigin(request, url);
    if (requestOrigin === url.origin) return request;
    return new Request(`${requestOrigin}${url.pathname}${url.search}`, request);
  } catch (cause: unknown) {
    console.error(
      `[server] could not determine request origin: ${cause instanceof Error ? cause.message : String(cause)}`,
    );
    return null;
  }
}

function getClientAddress(request: Request, server: BunFetchServer): string {
  if (addressHeader === "") {
    return server.requestIP(request)?.address ?? "";
  }
  const value = request.headers.get(addressHeader);
  if (value === null) {
    throw new Error(`Address header was specified with ADDRESS_HEADER=${addressHeader} but is absent from request`);
  }
  if (addressHeader !== "x-forwarded-for") return value;
  const addresses = value.split(",");
  if (xffDepth > addresses.length) {
    throw new Error(`XFF_DEPTH is ${xffDepth}, but only found ${addresses.length} addresses`);
  }
  return (addresses[addresses.length - xffDepth] ?? "").trim();
}

function isSafeMdCandidate(candidate: string): boolean {
  if (mdSiblingPathFor(candidate.replace(/\.md$/u, "")) !== candidate) return false;
  const root = resolve(prerenderedDir);
  return resolve(root, `.${candidate}`).startsWith(`${root}${sep}`);
}

async function servePrerenderedMd(pathname: string, mdPath: string): Promise<Response | null> {
  const prefix = /^\/ar(?=\/)/u.exec(mdPath)?.[0];
  const candidates = prefix ? [mdPath, mdPath.slice(prefix.length)] : [mdPath];
  for (const candidate of candidates) {
    if (!isSafeMdCandidate(candidate)) continue;
    const body = await readFile(join(prerenderedDir, candidate)).catch(() => null);
    if (body !== null) {
      const response = new Response(body, {
        headers: { "content-type": "text/markdown; charset=utf-8" },
      });
      applyHeaders(response, pathname);
      return response;
    }
  }
  return null;
}

async function routeNegotiated(request: Request, decodedPath: string): Promise<Response | null> {
  if (!isStaticMethod(request.method)) return null;
  if (isReaderMdPath(decodedPath)) {
    const md = await servePrerenderedMd(decodedPath, decodedPath);
    if (md !== null) return md;
  }
  const negotiation = negotiateMarkdownPath(decodedPath, request.headers.get("accept"));
  if (negotiation.kind === "not-acceptable") {
    const response = new Response(notAcceptableBody(negotiation.accept), {
      status: 406,
      headers: {
        "content-type": "text/plain; charset=utf-8",
        "cache-control": "no-store",
        vary: "Accept",
      },
    });
    applyHeaders(response, decodedPath);
    return response;
  }
  if (negotiation.kind === "markdown") {
    const md = await servePrerenderedMd(decodedPath, negotiation.mdPath);
    if (md !== null) return md;
  }
  return null;
}

const ssrLimiter = new SsrMissLimiter(parseSsrLimitConfig(process.env));
const edgeMarker = process.env.INGRESS_EDGE_MARKER;

function ssrLimitResponse(request: Request, server: BunFetchServer, pathname: string): Response | null {
  if (isHealthPath(pathname) || !isTranslatedReaderPath(pathname)) return null;
  const peer = server.requestIP(request)?.address ?? "";
  const ip = trustedClientIp(request, peer, edgeMarker);
  const decision = ssrLimiter.check(ip, hasLoggedInMarker(request.headers.get("cookie")));
  if (decision === null) return null;
  const response = new Response("Too many requests", {
    status: 429,
    headers: {
      "content-type": "text/plain; charset=utf-8",
      "cache-control": "no-store",
      "retry-after": String(decision.retryAfterSecs),
    },
  });
  applyHeaders(response, pathname);
  return response;
}

const packBudget = new OfflinePackBudget();

function packBudgetResponse(request: Request, server: BunFetchServer, pathname: string): Response | null {
  if (request.method !== "GET" || !packPattern.test(pathname)) return null;
  if (bun === undefined || !isSafeClientCandidate(pathname)) return null;
  const file = join(clientDir, pathname);
  if (!existsSync(file)) return null;
  const peer = server.requestIP(request)?.address ?? "";
  const ip = trustedClientIp(request, peer, edgeMarker);
  const decision = packBudget.charge(ip, bun.file(file).size, Date.now());
  if (decision === null) return null;
  const response = new Response("Offline pack download limit reached", {
    status: 429,
    headers: {
      "content-type": "text/plain; charset=utf-8",
      "cache-control": "no-store",
      "retry-after": String(decision.retryAfterSecs),
    },
  });
  applyHeaders(response, pathname);
  return response;
}

async function handleRequest(request: Request, server: BunFetchServer): Promise<Response> {
  const url = new URL(request.url);
  let decodedPath = url.pathname;
  try {
    decodedPath = decodeURIComponent(url.pathname);
  } catch {}

  const envModule = envModuleResponse(request, decodedPath);
  if (envModule !== null) return envModule;

  const negotiated = await routeNegotiated(request, decodedPath);
  if (negotiated !== null) return negotiated;

  const packLimited = packBudgetResponse(request, server, decodedPath);
  if (packLimited !== null) return packLimited;

  const staticResult =
    staticResponse(request, url.pathname, decodedPath) ?? staticResponse(request, decodedPath, decodedPath);
  if (staticResult !== null) return staticResult;

  const late = await lateStaticResponse(request, decodedPath);
  if (late !== null) return late;

  if (kitServer === null) {
    const response = new Response("Service unavailable (no build output)", {
      status: 503,
      headers: { "content-type": "text/plain; charset=utf-8" },
    });
    applyHeaders(response, decodedPath);
    return response;
  }

  const normalized = normalizeRequest(request);
  if (normalized === null) {
    const response = new Response("Bad Request", {
      status: 400,
      headers: { "content-type": "text/plain; charset=utf-8" },
    });
    applyHeaders(response, decodedPath);
    return response;
  }

  const limited = ssrLimitResponse(request, server, decodedPath);
  if (limited !== null) return limited;

  let response: Response;
  try {
    response = await kitServer.respond(normalized, {
      platform: { server },
      getClientAddress: () => getClientAddress(request, server),
    });
  } catch (cause: unknown) {
    console.error("[server] unhandled request error", cause);
    response = new Response("Internal Server Error", {
      status: 500,
      headers: { "content-type": "text/plain; charset=utf-8" },
    });
  }

  if ((response.headers.get("content-type") ?? "").startsWith("text/event-stream")) {
    server.timeout(request, 0);
    response.headers.set("x-accel-buffering", "no");
  }

  applyHeaders(response, decodedPath);
  return response;
}

const host = process.env.HOST ?? "0.0.0.0";
const port = Number(process.env.PORT ?? 3000);

if (!Number.isSafeInteger(port) || port < 1 || port > 65_535) {
  throw new Error(`[server] invalid PORT: ${process.env.PORT ?? ""}`);
}

function bodySizeLimit(): number {
  const raw = process.env.BODY_SIZE_LIMIT;
  if (raw === undefined) return 512 * 1024;
  if (raw === "Infinity") return Infinity;
  const match = /^(\d+(?:\.\d*)?|\.\d+)([KMG])?$/iu.exec(raw);
  if (match === null) throw new Error(`[server] invalid BODY_SIZE_LIMIT: ${raw}`);
  return Number(match[1]) * bodySizeMultiplier(match[2]?.toUpperCase());
}

function bodySizeMultiplier(suffix: string | undefined): number {
  if (suffix === "K") return 1024;
  if (suffix === "M") return 1024 ** 2;
  if (suffix === "G") return 1024 ** 3;
  return 1;
}

function idleTimeout(): number {
  const raw = process.env.CONNECTION_IDLE_TIMEOUT;
  if (raw === undefined) return 30;
  const value = Number(raw);
  if (!Number.isSafeInteger(value) || value < 0 || value > 255) {
    throw new Error(`[server] invalid CONNECTION_IDLE_TIMEOUT: ${raw}`);
  }
  return value;
}

if (bun !== undefined && !process.env.VITEST) assertInternalQuranEnv(process.env);

if (bun !== undefined && !process.env.VITEST && kitServer !== null) {
  const readFiles = new Map<string, string>();
  for (const [file] of handoff?.server_assets ?? []) readFiles.set(file, join(clientDir, file));
  await kitServer.init({
    env: bun.env,
    read: (file: string): ReadableStream<Uint8Array> | null => {
      const onDisk = readFiles.get(file);
      return onDisk === undefined ? null : bun.file(onDisk).stream();
    },
  });

  const server = bun.serve({
    hostname: host,
    port,
    idleTimeout: idleTimeout(),
    maxRequestBodySize: bodySizeLimit(),
    development: /^(1|true|yes|on)$/iu.test(process.env.DEVELOPMENT ?? ""),
    fetch: handleRequest,
  });

  console.log(`[server] listening on ${server.url}`);

  // why: a draining Bun server releases the event loop, so the shutdown deadline timer must stay referenced.
  const shutdownTimeout = Number(process.env.SHUTDOWN_TIMEOUT ?? 30);
  let shuttingDown = false;
  const shutdown = (reason: string): void => {
    void (async () => {
      if (shuttingDown) process.exit(1);
      shuttingDown = true;
      if (server.pendingRequests !== 0) {
        console.log(`Waiting for ${server.pendingRequests} requests to finish before shutting down...`);
      }
      let deadline: ReturnType<typeof setTimeout> | undefined;
      const drained = await Promise.race([
        server.stop().then(() => true),
        new Promise<boolean>((markDrained) => {
          deadline = setTimeout(() => markDrained(false), shutdownTimeout * 1000);
        }),
      ]);
      clearTimeout(deadline);
      if (!drained) await server.stop(true);
      process.emit("sveltekit:shutdown", reason);
    })();
  };
  process.on("SIGTERM", () => shutdown("SIGTERM"));
  process.on("SIGINT", () => shutdown("SIGINT"));
}
