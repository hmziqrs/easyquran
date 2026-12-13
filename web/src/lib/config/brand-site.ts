import { hmziq } from "@hmziqrs/brand-core/presets/hmziq";
import { defineSite, type Site } from "@hmziqrs/brand-core/site";

import { SITE } from "#lib/config/site.js";

export const BRAND_SITE: Site = defineSite({
  preset: hmziq,
  id: "easyquran",
  url: SITE.url,
  name: SITE.name,
  github: SITE.github,
  socials: [
    { platform: "instagram", href: "https://instagram.com/easyquranfyi", handle: "easyquranfyi" },
    { platform: "x", href: "https://x.com/easyquranfyi", handle: "easyquranfyi" },
    { platform: "facebook", href: "https://facebook.com/easyquranfyi", handle: "easyquranfyi" },
    { platform: "tiktok", href: "https://tiktok.com/@easyquranfyi", handle: "easyquranfyi" },
    { platform: "threads", href: "https://threads.net/@easyquranfyi", handle: "easyquranfyi" },
    { platform: "bluesky", href: "https://bsky.app/profile/easyquran.fyi", handle: "easyquran.fyi" },
  ],
});
