import { resolve } from "$app/paths";
import type { Path, ResolvedPathname } from "$app/types";

const resolveAny = resolve as unknown;
const resolveWide = resolveAny as (pathname: Path) => ResolvedPathname;

export const resolveHref = (href: Path): ResolvedPathname => resolveWide(href);
