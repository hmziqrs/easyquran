import { secondsUntilUtcMidnight, utcDateKey } from "#lib/home/daily-ayah.js";
import { loadDailyAyah } from "#lib/server/daily-ayah.js";

import type { PageServerLoad } from "./$types";

export const prerender = false;

export const load: PageServerLoad = ({ setHeaders }) => {
  const now = new Date();
  const date = utcDateKey(now);
  const daily = loadDailyAyah(date);
  setHeaders({
    "cache-control": daily ? `public, max-age=${secondsUntilUtcMidnight(now)}` : "no-store",
  });
  return { daily, date };
};
