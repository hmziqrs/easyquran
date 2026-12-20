import { readFile } from "node:fs/promises";

const LOCALES = ["en", "ar"] as const;
type Locale = (typeof LOCALES)[number];

const DOMAINS = [
  "messages",
  "messages/reader",
  "messages/auth",
  "messages/account",
  "messages/appeal",
  "messages/native",
] as const;

type Domain = (typeof DOMAINS)[number];
type CatalogMap = Map<string, unknown>;
type Signature =
  | readonly ["literal", string]
  | readonly ["text"]
  | readonly ["text", string[]]
  | readonly ["array", Signature[]]
  | readonly ["object", (readonly [string, Signature])[]]
  | readonly [string];

const readCatalog = async (domain: Domain, locale: Locale): Promise<unknown> => {
  const path = new URL(`../${domain}/${locale}.json`, import.meta.url);
  return JSON.parse(await readFile(path, "utf8")) as unknown;
};

const flatten = (value: unknown, prefix = "", out: CatalogMap = new Map()): CatalogMap => {
  if (value !== null && typeof value === "object" && !Array.isArray(value)) {
    for (const [key, child] of Object.entries(value)) {
      flatten(child, prefix ? `${prefix}.${key}` : key, out);
    }
  } else {
    out.set(prefix, value);
  }
  return out;
};

const signature = (value: unknown, structural = false, complex = false): Signature => {
  if (typeof value === "string") {
    if (structural) return ["literal", value];
    if (complex) return ["text"];
    const parameters = [...value.matchAll(/\{\s*([A-Za-z][A-Za-z0-9_]*)\s*\}/gu)]
      .map((match) => match[1] ?? "")
      .sort((a, b) => a.localeCompare(b));
    return ["text", parameters];
  }
  if (Array.isArray(value)) {
    return ["array", value.map((item) => signature(item, structural, true))];
  }
  if (value !== null && typeof value === "object") {
    return [
      "object",
      Object.entries(value)
        .sort(([a], [b]) => a.localeCompare(b))
        .map(
          ([key, child]) => [key, signature(child, key === "declarations" || key === "selectors", complex)] as const,
        ),
    ];
  }
  return [typeof value];
};

function fail(message: string): never {
  throw new Error(`[i18n] ${message}`);
}

const catalogs = new Map<Locale, Map<Domain, CatalogMap>>(
  await Promise.all(
    LOCALES.map(async (locale): Promise<readonly [Locale, Map<Domain, CatalogMap>]> => {
      const domains = new Map<Domain, CatalogMap>();
      for (const domain of DOMAINS) {
        domains.set(domain, flatten(await readCatalog(domain, locale)));
      }
      return [locale, domains] as const;
    }),
  ),
);

const compareCatalog = (source: CatalogMap, candidate: CatalogMap, label: string): void => {
  const missing = [...source.keys()].filter((key) => !candidate.has(key));
  const unknown = [...candidate.keys()].filter((key) => !source.has(key));
  if (missing.length) fail(`${label} missing: ${missing.join(", ")}`);
  if (unknown.length) fail(`${label} unknown: ${unknown.join(", ")}`);
  for (const [key, sourceValue] of source) {
    const targetValue = candidate.get(key);
    if (JSON.stringify(signature(sourceValue)) !== JSON.stringify(signature(targetValue))) {
      fail(`${label} shape/parameter mismatch: ${key}`);
    }
  }
};

const enDomains = catalogs.get("en");
if (!enDomains) fail("en catalog missing");

for (const domain of DOMAINS) {
  const source = enDomains.get(domain);
  if (!source) fail(`${domain}/en catalog missing`);
  for (const locale of LOCALES.slice(1)) {
    const candidate = catalogs.get(locale)?.get(domain);
    if (!candidate) fail(`${domain}/${locale} catalog missing`);
    compareCatalog(source, candidate, `${domain}/${locale}`);
  }
}

const byLocale = new Map<Locale, CatalogMap>(
  LOCALES.map((locale): readonly [Locale, CatalogMap] => {
    const localeDomains = catalogs.get(locale);
    if (!localeDomains) fail(`${locale} catalog missing`);
    const merged: CatalogMap = new Map();
    for (const domain of DOMAINS) {
      const domainCatalog = localeDomains.get(domain);
      if (!domainCatalog) fail(`${domain}/${locale} catalog missing`);
      for (const [key, value] of domainCatalog) {
        if (merged.has(key)) fail(`duplicate ${locale} key across domains: ${key}`);
        if (typeof value === "string" && value.trim() === "") {
          fail(`empty ${locale} message: ${key}`);
        }
        merged.set(key, value);
      }
    }
    return [locale, merged] as const;
  }),
);

const base = byLocale.get("en");
if (!base) fail("en catalog missing");
for (const locale of LOCALES.slice(1)) {
  const catalog = byLocale.get(locale);
  if (!catalog) fail(`${locale} catalog missing`);
  compareCatalog(base, catalog, locale);
}

console.log(`[i18n] ${base.size} messages valid across ${LOCALES.join(", ")}`);
