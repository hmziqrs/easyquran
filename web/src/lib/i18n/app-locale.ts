import { getContext, setContext } from "svelte";

import { DEFAULT_UI_LOCALE, type UiLocale } from "#lib/i18n/locales.js";

const APP_LOCALE_KEY = "easyquran.app-locale";

export function setAppLocale(locale: UiLocale): void {
  setContext(Symbol.for(APP_LOCALE_KEY), locale);
}

export function appLocale(fallback: UiLocale = DEFAULT_UI_LOCALE): UiLocale {
  return getContext<UiLocale | undefined>(Symbol.for(APP_LOCALE_KEY)) ?? fallback;
}
