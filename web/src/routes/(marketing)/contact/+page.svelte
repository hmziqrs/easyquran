<script lang="ts">
  import { IconTile, OutlineCard } from "@hmziqrs/brand-svelte";
  import { page } from "$app/state";
  import { Icon, Page, PageHeader, Seo } from "#lib/components/index.js";
  import { SITE } from "#lib/config/site.js";
  import { resolveContactCopy } from "#lib/i18n/contact-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { externalLinkAttrs } from "#lib/utils.js";

  let { data } = $props();

  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const copy = $derived(resolveContactCopy(locale));
</script>

<Seo
  path="/contact"
  schemaSubtype="ContactPage"
  title={copy.seo.title}
  description={copy.seo.description}
  inLanguage={locale}
/>

<Page measure="wide">
  <div class="max-w-[680px]">
    <PageHeader title={copy.heading} lede={copy.intro} />
  </div>

  <ul class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
    <li>
      <OutlineCard href="mailto:{SITE.contactEmail}" class="group h-full gap-4">
        <div class="flex items-center justify-between gap-3">
          <IconTile tone="brand">
            <Icon name="mail" size={18} />
          </IconTile>
          <Icon
            name="arrow-right"
            size={16}
            class="text-muted-foreground transition-colors group-hover:text-foreground rtl:-scale-x-100"
          />
        </div>
        <div class="flex flex-col gap-1">
          <span class="text-sm text-muted-foreground">{copy.emailTitle}</span>
          <span class="truncate text-lg font-medium text-foreground">{SITE.contactEmail}</span>
        </div>
      </OutlineCard>
    </li>

    <li>
      <OutlineCard href="mailto:{SITE.abuseEmail}" class="group h-full gap-4">
        <div class="flex items-center justify-between gap-3">
          <IconTile tone="brand">
            <Icon name="mail" size={18} />
          </IconTile>
          <Icon
            name="arrow-right"
            size={16}
            class="text-muted-foreground transition-colors group-hover:text-foreground rtl:-scale-x-100"
          />
        </div>
        <div class="flex flex-col gap-1">
          <span class="text-sm text-muted-foreground">{copy.abuseTitle}</span>
          <span class="truncate text-lg font-medium text-foreground">{SITE.abuseEmail}</span>
        </div>
      </OutlineCard>
    </li>

    <li>
      <OutlineCard
        href={data.owner.x}
        {...externalLinkAttrs(data.owner.x, { me: true })}
        class="group h-full gap-4"
      >
        <div class="flex items-center justify-between gap-3">
          <IconTile tone="brand">
            <Icon name="x-brand" size={16} />
          </IconTile>
          <Icon
            name="arrow-right"
            size={16}
            class="text-muted-foreground transition-colors group-hover:text-foreground rtl:-scale-x-100"
          />
        </div>
        <div class="flex flex-col gap-1">
          <span class="text-sm text-muted-foreground">{copy.xTitle}</span>
          <span class="truncate text-lg font-medium text-foreground">{data.owner.xHandle}</span>
        </div>
      </OutlineCard>
    </li>
  </ul>
</Page>
