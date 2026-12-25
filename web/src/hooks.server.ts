import { randomBytes } from "node:crypto";

import { building } from "$app/env";
import type { RequestEvent } from "@sveltejs/kit";
import type { Handle, ServerInit } from "@sveltejs/kit/hooks";

import { APPEAL_HEADERS, isAppealPath } from "#lib/appeal/route.js";
import { QURAN } from "#lib/config/site.js";
import { SURAH_COUNT } from "#lib/data/quran-data.js";
import { isUiLocale, uiDirection, type UiDirection, type UiLocale } from "#lib/i18n/locales.js";
import { MARKETING_PATHS, MARKETING_PUBLICATIONS, type MarketingPageId } from "#lib/i18n/marketing.js";
import { paraglideMiddleware } from "#lib/paraglide/server.js";
import { READER_MORE_PARAM } from "#lib/reader/more-param.js";
import {
  agentNotFoundMarkdown,
  appendVaryAccept,
  mdSiblingRequest,
  notAcceptableBody,
  preferredType,
} from "#lib/server/markdown-negotiation.js";
import { QURAN_DATA } from "#lib/server/quran-data.js";
import { clearCachedHtml, diskCacheKey, getCachedHtml, setCachedHtml } from "#lib/server/quran-disk-cache.js";
import {
  localizedReaderLocale,
  parseReaderRoute,
  rubRedirectTarget,
  surahLocalRedirectTarget,
  tafsirRedirectTarget,
  type ParsedReaderRoute,
} from "#lib/server/reader-route.js";

const IMMUTABLE = "public, max-age=31536000, immutable";

const NEGOTIABLE_TYPES = ["text/html", "text/markdown"];

const NONCE_PLACEHOLDER = "%csp-nonce%";

function freshNonce(): string {
  return randomBytes(16).toString("base64");
}

function translationRouteCacheKey(route: ParsedReaderRoute | null, uiLocale: UiLocale | null): string | null {
  if (!uiLocale) return null;
  if (route?.type === "translated-snippet") {
    return `${diskCacheKey(route.sourceId, "azkar", route.slug)}__ui-${uiLocale}`;
  }
  if (route?.type !== "translation") return null;
  return `${diskCacheKey(route.sourceId, route.cacheKind, route.index)}__ui-${uiLocale}`;
}

function withTrailingSlash(value: string): string {
  return value.endsWith("/") ? value : `${value}/`;
}

function buildCsp(nonce: string | undefined): string {
  const api = QURAN.apiBase ? withTrailingSlash(QURAN.apiBase) : "";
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
  if (api) connectSrc.push(api);
  if (import.meta.env.DEV) {
    connectSrc.push("http://localhost:*", "ws://localhost:*", "wss://localhost:*");
  }
  const scriptSrc = ["'self'", "'wasm-unsafe-eval'"];
  if (nonce) scriptSrc.push(`'nonce-${nonce}'`);
  scriptSrc.push("https://www.gstatic.com", "https://www.googletagmanager.com");
  scriptSrc.push("https://challenges.cloudflare.com");
  connectSrc.push("https://challenges.cloudflare.com");
  if (import.meta.env.DEV) {
    scriptSrc.push("'unsafe-eval'");
  }
  return [
    "default-src 'self'",
    `script-src ${scriptSrc.join(" ")}`,
    `connect-src ${connectSrc.join(" ")}`,
    "media-src 'self' blob: https://verses.quran.foundation https://mirrors.quranicaudio.com",
    "worker-src 'self' blob:",
    "img-src 'self' data: https:",
    "style-src 'self' 'unsafe-inline'",
    "frame-src 'self' https://challenges.cloudflare.com",
    "object-src 'none'",
    "base-uri 'self'",
    "frame-ancestors 'none'",
  ].join("; ");
}

export function hasNoStore(response: Response): boolean {
  const cc = response.headers.get("cache-control");
  return cc !== null && /no-store/i.test(cc);
}

const AUTH_COOKIE_RE = /(?:^|;)\s*ruxlog\.auth=[^;\s]/u;

export function hasAuthMarker(cookieHeader: string | null): boolean {
  return cookieHeader !== null && AUTH_COOKIE_RE.test(cookieHeader);
}

function responseSetsCookie(response: Response): boolean {
  if (response.headers.get("set-cookie")) return true;
  const getter = (response.headers as Headers & { getSetCookie?: () => string[] }).getSetCookie;
  return typeof getter === "function" && getter.call(response.headers).length > 0;
}

function isImmutableAssetPath(pathname: string): boolean {
  return pathname.startsWith("/_app/immutable/") || pathname.startsWith("/_quran/tanzil/");
}

function applyCacheControl(response: Response, pathname: string, requestHasAuthCookie: boolean): void {
  const translationPending = response.headers.get("x-eq-translation-pending");
  const readerCacheable = response.headers.has("x-easyquran-quran-cache");
  const privateMode = (requestHasAuthCookie && !readerCacheable) || responseSetsCookie(response);
  const isRedirect = response.status >= 300 && response.status < 400;
  const isImmutableAsset = isImmutableAssetPath(pathname);
  if (privateMode && !isImmutableAsset) {
    response.headers.set("Cache-Control", "private, no-store");
  } else if (response.status >= 500 || hasNoStore(response) || translationPending) {
    response.headers.set("Cache-Control", "no-store");
  } else if (!isRedirect) {
    response.headers.set("Cache-Control", isImmutableAsset ? IMMUTABLE : "no-cache");
  }
}

export function applyHeaders(response: Response, pathname: string, requestHasAuthCookie = false, nonce?: string): void {
  response.headers.set("Content-Security-Policy", buildCsp(nonce));
  response.headers.set("X-Content-Type-Options", "nosniff");
  response.headers.set("Referrer-Policy", "strict-origin-when-cross-origin");
  response.headers.set("Permissions-Policy", "camera=(), microphone=(self), geolocation=()");
  response.headers.set("Strict-Transport-Security", "max-age=31536000; includeSubDomains");
  applyCacheControl(response, pathname, requestHasAuthCookie);
  const textVariant = pathname.endsWith(".md") || pathname.endsWith(".txt");
  if (textVariant) {
    response.headers.set("X-Robots-Tag", "noindex, follow");
  }
  if (textVariant || mdSiblingRequest(pathname) !== null || response.status === 404) {
    appendVaryAccept(response.headers);
  }
  if (isAppealPath(pathname)) {
    for (const [name, value] of Object.entries(APPEAL_HEADERS)) {
      response.headers.set(name, value);
    }
  }
}

interface DocumentAttributes {
  readonly lang: string;
  readonly dir: UiDirection;
}

interface NonceHolder {
  nonce?: string;
}

function documentAttributes(uiLocale: UiLocale | null): DocumentAttributes {
  if (uiLocale) return { lang: uiLocale, dir: uiDirection(uiLocale) };
  return { lang: "en", dir: "ltr" };
}

function transformRootHtml(html: string, attributes: DocumentAttributes): string {
  return html.replace('lang="%lang%"', `lang="${attributes.lang}"`).replace('dir="%dir%"', `dir="${attributes.dir}"`);
}

function tagInlineScripts(html: string, nonce: string): string {
  return html.replaceAll("<script>", `<script nonce="${nonce}">`);
}

function legacyPrefixTarget(pathname: string): string | null {
  if (pathname === "/en") return "/";
  if (pathname.startsWith("/en/")) return pathname.slice(3);
  if (pathname === "/ar/app") return "/ar/surah";
  if (pathname.startsWith("/ar/app/")) return `/ar${pathname.slice(7)}`;
  if (pathname === "/app") return "/surah";
  if (pathname.startsWith("/app/")) return pathname.slice(4);
  return null;
}

function normalizeLegacyAppTarget(target: string): string {
  if (target === "/app") return "/surah";
  if (target.startsWith("/app/")) return target.slice(4);
  return target;
}

function isSafeRedirectDestination(location: string, destination: string, origin: string): boolean {
  if (!location.startsWith("/") || location.startsWith("//")) return false;
  return new URL(destination, origin).origin === origin;
}

function legacyPrefixRedirect(event: RequestEvent): Response | null {
  const rawTarget = legacyPrefixTarget(event.url.pathname);
  if (rawTarget === null) return null;
  const target = normalizeLegacyAppTarget(rawTarget);
  const search = building ? "" : event.url.search;
  const inboundHash = building ? "" : event.url.hash;
  const arPrefixed = target === "/ar" || target.startsWith("/ar/");
  const prefix = arPrefixed ? "/ar" : "";
  const rel = arPrefixed ? target.slice(3) : target;
  const aliased = numericAliasPath(rel);
  const local = aliased ? null : (surahLocalRedirectTarget(rel) ?? rubRedirectTarget(rel));
  let location = prefix + (aliased ?? local?.path ?? rel);
  if (local && !inboundHash) location += local.fragment;
  const destination = `${location}${search}${inboundHash}`;
  if (!isSafeRedirectDestination(location, destination, event.url.origin)) {
    return new Response("Invalid legacy path", {
      status: 400,
      headers: { "cache-control": "no-store" },
    });
  }
  return new Response(null, {
    status: 308,
    headers: {
      location: destination,
      "cache-control": "public, max-age=86400",
    },
  });
}

interface ReaderRequestBase {
  prefix: string;
  rel: string;
}

function readerRequestBase(pathname: string): ReaderRequestBase {
  if (pathname === "/ar" || pathname.startsWith("/ar/")) {
    return { prefix: "/ar", rel: pathname.slice(3) };
  }
  return { prefix: "", rel: pathname };
}

function numericAliasPath(rel: string): string | null {
  const match = /^\/([1-9][0-9]*)$/u.exec(rel);
  if (!match) return null;
  const num = Number(match[1]);
  const surah = num >= 1 && num <= SURAH_COUNT ? QURAN_DATA.surahByNum(num) : undefined;
  return surah ? `/${surah.slug}` : null;
}

function numericChapterRedirect(event: RequestEvent): Response | null {
  const base = readerRequestBase(event.url.pathname);
  const slug = numericAliasPath(base.rel);
  if (!slug) return null;
  const tail = building ? "" : `${event.url.search}${event.url.hash}`;
  return new Response(null, {
    status: 308,
    headers: {
      location: `${base.prefix}${slug}${tail}`,
      "cache-control": "public, max-age=86400",
    },
  });
}

function surahLocalPageRedirect(event: RequestEvent): Response | null {
  const base = readerRequestBase(event.url.pathname);
  const target = surahLocalRedirectTarget(base.rel) ?? rubRedirectTarget(base.rel);
  if (!target) return null;
  const search = building ? "" : event.url.search;
  const inboundHash = building ? "" : event.url.hash;
  const fragment = inboundHash || target.fragment;
  return new Response(null, {
    status: 308,
    headers: { location: `${base.prefix}${target.path}${search}${fragment}` },
  });
}

function tafsirRouteRedirect(event: RequestEvent): Response | null {
  const base = readerRequestBase(event.url.pathname);
  const target = tafsirRedirectTarget(base.rel);
  if (!target) return null;
  const params = new URLSearchParams(building ? "" : event.url.search.slice(1));
  const more = params.get(READER_MORE_PARAM);
  const ids =
    more !== null
      ? more
          .split(",")
          .map((part) => part.trim())
          .filter(Boolean)
      : [];
  if (!ids.includes(target.moreId)) ids.push(target.moreId);
  params.set(READER_MORE_PARAM, ids.join(","));
  const inboundHash = building ? "" : event.url.hash;
  const fragment = inboundHash || (target.fragment ?? "");
  const location = `${base.prefix}${target.path}?${params.toString()}${fragment}`;
  return new Response(null, {
    status: 308,
    headers: { location, "cache-control": "public, max-age=86400" },
  });
}

function notFound(event: RequestEvent): Response {
  if (prefersMarkdown(event)) {
    return new Response(agentNotFoundMarkdown(), {
      status: 404,
      headers: { "content-type": "text/markdown; charset=utf-8", vary: "Accept" },
    });
  }
  return new Response("Not found", {
    status: 404,
    headers: { "content-type": "text/plain; charset=utf-8" },
  });
}

function notAcceptable(accept: string): Response {
  return new Response(notAcceptableBody(accept), {
    status: 406,
    headers: {
      "cache-control": "no-store",
      "content-type": "text/plain; charset=utf-8",
      vary: "Accept",
    },
  });
}

function prefersMarkdown(event: RequestEvent): boolean {
  return (
    event.request.method === "GET" &&
    !event.isDataRequest &&
    !event.isSubRequest &&
    preferredType(event.request.headers.get("accept"), NEGOTIABLE_TYPES) === "text/markdown"
  );
}

async function resolveRequest(
  event: RequestEvent,
  resolve: Parameters<Handle>[0]["resolve"],
  uiLocale: UiLocale | null,
  readerRoute: ParsedReaderRoute | null,
): Promise<{ response: Response; nonce: string }> {
  const key = translationRouteCacheKey(readerRoute, uiLocale);
  const cacheable =
    event.request.method === "GET" && !event.isDataRequest && key !== null && !event.url.pathname.endsWith(".md");
  const attributes = documentAttributes(uiLocale);
  const nonce = freshNonce();
  const resolveOpts = {
    transformPageChunk: ({ html }: { html: string }) => {
      const out = transformRootHtml(html, attributes);
      return building ? out : tagInlineScripts(out, nonce);
    },
  };

  if (cacheable) {
    const hit = await getCachedHtml(key);
    if (hit !== null) {
      const response = new Response(hit.replaceAll(NONCE_PLACEHOLDER, nonce), {
        headers: {
          "content-type": "text/html; charset=utf-8",
          "server-timing": 'quran_ssr_cache;desc="hit"',
          "x-easyquran-quran-cache": "hit",
        },
      });
      return { response, nonce };
    }
    const response = await resolve(event, resolveOpts);
    const contentType = response.headers.get("content-type") ?? "";
    const setsCookie = responseSetsCookie(response);
    if (
      !setsCookie &&
      response.status === 200 &&
      contentType.includes("text/html") &&
      !response.headers.get("x-eq-translation-pending")
    ) {
      const clone = response.clone();
      await clone
        .text()
        .then((html) => setCachedHtml(key, html.replaceAll(`nonce="${nonce}"`, `nonce="${NONCE_PLACEHOLDER}"`)))
        .catch(() => {});
    }
    response.headers.set("server-timing", 'quran_ssr_cache;desc="miss"');
    response.headers.set("x-easyquran-quran-cache", "miss");
    return { response, nonce };
  }

  return { response: await resolve(event, resolveOpts), nonce };
}

const EN_ONLY_MARKETING_AR_PATHS: ReadonlySet<string> = new Set(
  (Object.keys(MARKETING_PUBLICATIONS) as MarketingPageId[])
    .filter((id) => {
      const locales: readonly string[] = MARKETING_PUBLICATIONS[id];
      return !locales.includes("ar");
    })
    .map((id) => `/ar${MARKETING_PATHS[id]}`),
);

const PRODUCT_ROUTE_IDS: ReadonlySet<string> = new Set([
  "/(application)/search",
  "/(application)/settings",
  "/(application)/downloads",
  "/(application)/bookmarks",
  "/(application)/yours",
  "/(application)/yours/cards/[id]",
  "/(application)/azkar",
  "/(application)/azkar/[slug]",
]);

async function negotiateMarkdownSibling(
  event: RequestEvent,
  mdSibling: { mdPath: string } | null,
): Promise<Response | null> {
  if (mdSibling === null || event.request.method !== "GET" || event.isDataRequest || event.isSubRequest) {
    return null;
  }
  const accept = event.request.headers.get("accept");
  const chosen = preferredType(accept, NEGOTIABLE_TYPES);
  if (accept !== null && chosen === null) {
    return notAcceptable(accept);
  }
  if (chosen !== "text/markdown") return null;
  const md = await event.fetch(mdSibling.mdPath.replace(/^\/ar(?=\/)/u, "")).catch(() => null);
  if (!md?.ok) return null;
  return new Response(await md.text(), {
    headers: {
      "content-type": "text/markdown; charset=utf-8",
      "x-robots-tag": "noindex, follow",
      vary: "Accept",
    },
  });
}

function shouldUseI18n(pathname: string): boolean {
  const normalized = pathname.replace(/\/+$/u, "") || "/";
  return (
    pathname === "/" ||
    pathname === "/ar" ||
    (pathname.startsWith("/ar/") && !EN_ONLY_MARKETING_AR_PATHS.has(normalized))
  );
}

async function resolveRouteResponse(
  event: RequestEvent,
  resolve: Parameters<Handle>[0]["resolve"],
): Promise<{ response: Response; nonce?: string }> {
  const { pathname } = event.url;
  const readerRedirect = numericChapterRedirect(event) ?? surahLocalPageRedirect(event) ?? tafsirRouteRedirect(event);
  if (readerRedirect) return { response: readerRedirect };

  const readerLocale = localizedReaderLocale(pathname);
  if (readerLocale && !parseReaderRoute(event.route.id, event.params) && !PRODUCT_ROUTE_IDS.has(event.route.id ?? "")) {
    return { response: notFound(event) };
  }

  if (shouldUseI18n(pathname)) {
    const resolved: NonceHolder = {};
    const response = await paraglideMiddleware(event.request, async ({ locale }) => {
      if (!isUiLocale(locale)) return notFound(event);
      const readerRoute = readerLocale ? parseReaderRoute(event.route.id, event.params) : null;
      const out = await resolveRequest(event, resolve, locale, readerRoute);
      resolved.nonce = out.nonce;
      return out.response;
    });
    return { response, nonce: resolved.nonce };
  }

  return resolveRequest(event, resolve, "en", parseReaderRoute(event.route.id, event.params));
}

function applyMarkdownFallbackAndLink(
  event: RequestEvent,
  input: Response,
  mdSibling: { mdPath: string } | null,
  negotiated: boolean,
): Response {
  let response = input;
  const contentType = response.headers.get("content-type") ?? "";
  if (response.status === 404 && !contentType.includes("text/markdown") && prefersMarkdown(event)) {
    response = new Response(agentNotFoundMarkdown(), {
      status: 404,
      headers: { "content-type": "text/markdown; charset=utf-8", vary: "Accept" },
    });
  }
  if (mdSibling !== null && !negotiated) {
    appendVaryAccept(response.headers);
    if ((response.headers.get("content-type") ?? "").includes("text/html")) {
      const link = `<${mdSibling.mdPath}>; rel="alternate"; type="text/markdown"`;
      const existingLink = response.headers.get("link");
      response.headers.set("Link", existingLink ? `${existingLink}, ${link}` : link);
    }
  }
  return response;
}

export const init: ServerInit = async () => {
  if (!building) await clearCachedHtml();
};

export const handle: Handle = async ({ event, resolve }) => {
  const { pathname } = event.url;
  const requestHasAuthCookie = hasAuthMarker(event.request.headers.get("cookie"));
  const mdSibling = mdSiblingRequest(pathname);
  let response = await negotiateMarkdownSibling(event, mdSibling);
  const negotiated = response !== null;
  let nonce: string | undefined;

  response ??= legacyPrefixRedirect(event);

  if (!response) {
    const resolved = await resolveRouteResponse(event, resolve);
    response = resolved.response;
    nonce = resolved.nonce;
  }

  response = applyMarkdownFallbackAndLink(event, response, mdSibling, negotiated);
  applyHeaders(response, pathname, requestHasAuthCookie, nonce);
  return response;
};
