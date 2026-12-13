import { hmziq } from "@hmziqrs/brand-core/presets/hmziq";
import { defineSite, type Site } from "@hmziqrs/brand-core/site";

import { SITE } from "#lib/config/site.js";

export const BRAND_SITE: Site = defineSite({
  preset: hmziq,
  id: "easyquran",
  url: SITE.url,
  name: SITE.name,
  github: SITE.github,
});
