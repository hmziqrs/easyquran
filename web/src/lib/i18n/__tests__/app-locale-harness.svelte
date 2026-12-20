<script lang="ts">
  import { untrack } from "svelte";
  import { appLocale, setAppLocale } from "#lib/i18n/app-locale.js";
  import { getBookmarksCopy } from "#lib/i18n/bookmarks-copy.js";
  import type { UiLocale } from "#lib/i18n/locales.js";

  let { locale = null }: { locale?: UiLocale | null } = $props();
  const initialLocale = untrack(() => locale);
  if (initialLocale !== null) setAppLocale(initialLocale);
  const copy = getBookmarksCopy(appLocale());
</script>

<p data-locale={copy.locale} data-direction={copy.direction}>{copy.title} · {copy.defaultBadge} · {copy.foldersHeading}</p>
