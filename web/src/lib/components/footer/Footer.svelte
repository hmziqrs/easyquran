<script lang="ts">
  import SiteFooter from "@hmziqrs/brand-svelte/components/site-footer.svelte";
  import type { FooterColumn } from "@hmziqrs/brand-core/vocabulary";
  import { focusRing } from "@hmziqrs/brand-core/recipes";

  import MaterialLogo from "#lib/components/brand/MaterialLogo.svelte";
  import { SITE } from "#lib/config/site.js";
  import type {
    FooterLink,
    FooterResolvedCopy,
    MarketingFooterLinks,
  } from "#lib/i18n/marketing-copy.js";
  import { version } from "$app/env";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { cn, externalLinkAttrs } from "#lib/utils.js";

  let {
    year,
    copy,
    links,
    homeHref = "/",
  }: {
    year: number;
    copy: FooterResolvedCopy;
    links: MarketingFooterLinks;
    homeHref?: `/${string}`;
  } = $props();

  const brand = SITE.name.toLowerCase();

  function column(title: string, items: FooterLink[]): FooterColumn {
    return {
      title,
      links: items.map((item) => ({ label: item.label, href: publicHref(item.href) })),
    };
  }

  const columns = $derived(
    [
      column(copy.productHeading, links.product),
      column(copy.companyHeading, links.company),
      column(copy.legalHeading, links.legal),
    ].filter((c) => c.links.length > 0),
  );

  const creditLink = cn(
    "rounded-control text-foreground transition-colors hover:text-brand-ink",
    focusRing,
  );
</script>

<MaterialLogo name={brand}>
  <SiteFooter
    variant="columns"
    wordmark={brand}
    href={publicHref(homeHref)}
    lede={copy.blurb}
    {columns}
    status={{ label: `v${version}`, href: publicHref("/changelog") }}
    family={false}
    legal={`© ${year} ${brand}. ${copy.builtBy} `}
  >
    {#snippet legalAfter()}
      <a class={creditLink} href={SITE.ownerUrl} {...externalLinkAttrs(SITE.ownerUrl, { me: true })}
        >{SITE.owner}</a
      >
    {/snippet}
  </SiteFooter>
</MaterialLogo>
