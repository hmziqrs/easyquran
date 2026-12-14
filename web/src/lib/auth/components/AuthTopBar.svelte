<script lang="ts">
  import { Brand } from "#lib/components/brand/index.js";
  import { cn } from "#lib/utils.js";
  import type { UiLocale } from "#lib/i18n/locales.js";
  import {
    marketingHomeHref,
    marketingReaderHomeHref,
  } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";

  let {
    locale,
    readLabel,
    class: className = "",
  }: { locale: UiLocale; readLabel: string; class?: string } = $props();
</script>

<header
  class={cn(
    "flex items-center justify-between gap-4 border-b border-border px-4 py-3 sm:px-8",
    className,
  )}
>
  <Brand homeHref={marketingHomeHref(locale)} />
  <a
    href={publicHref(marketingReaderHomeHref(locale))}
    class="inline-flex h-9 items-center rounded-control px-3 text-sm font-medium text-muted-foreground transition-colors hover:text-foreground"
    >{readLabel}</a
  >
</header>
