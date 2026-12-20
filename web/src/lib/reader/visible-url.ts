import type { Page, ReadonlyURL } from "$app/state";

export function visibleUrl(page: Page): ReadonlyURL {
  return page.shallow?.url ?? page.url;
}

export function locationMatchesVisibleUrl(page: Page): boolean {
  return window.location.pathname === visibleUrl(page).pathname;
}
