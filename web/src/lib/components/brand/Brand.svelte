<script lang="ts">
  import Wordmark from "@hmziqrs/brand-svelte/components/wordmark.svelte";
  import { focusRing } from "@hmziqrs/brand-core/recipes";
  import { cn } from "#lib/utils.js";
  import { SITE } from "#lib/config/site.js";
  import { publicHref } from "#lib/i18n/public-href.js";

  let {
    class: className = "",
    homeHref = "/",
    homeLabel = `${SITE.name} · home`,
    tone = "default",
  }: {
    class?: string;
    homeHref?: `/${string}`;
    homeLabel?: string;
    tone?: "default" | "on-accent";
  } = $props();

  const brand = SITE.name.toLowerCase();
  const onAccent = $derived(tone === "on-accent");
</script>

<a
  class={cn("inline-flex items-baseline gap-2 rounded-control text-xl", focusRing, className)}
  href={publicHref(homeHref)}
  aria-label={homeLabel}
>
  <Wordmark
    name={brand}
    glint={!onAccent}
    class={onAccent ? "text-primary-foreground [&>i]:bg-primary-foreground" : undefined}
  />
</a>
