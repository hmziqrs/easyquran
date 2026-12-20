import { resolve } from "$app/paths";

export type PublicHref = `/${string}`;

const resolveAny = resolve as unknown;
const resolvePublicHref = resolveAny as (pathname: string) => string;

export function publicHref(href: PublicHref): string {
  if (href.startsWith("//") || href.includes("\\") || /\p{Cc}/u.test(href)) {
    throw new TypeError(`Invalid public href: ${href}`);
  }
  return resolvePublicHref(href.slice(1));
}
