const TEXT_VARIANT_PATH = /^\/[a-z0-9][a-z0-9-]*\.(?:md|txt)$/u;

export function isLocalizedTextVariant(rawPathname: string, candidatePathname: string): boolean {
  if (!rawPathname.startsWith("/ar/")) return false;
  return rawPathname.slice(3) === candidatePathname && TEXT_VARIANT_PATH.test(candidatePathname);
}
