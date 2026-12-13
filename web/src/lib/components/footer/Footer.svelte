<script lang="ts">
  import { FooterColumns, FooterFamily, FooterSocials, type FooterColumn } from "@hmziqrs/brand-svelte";

  import BrandMark from "#lib/components/brand/BrandMark.svelte";
  import { SITE } from "#lib/config/site.js";
  import type {
    FooterLink,
    FooterResolvedCopy,
    MarketingFooterLinks,
  } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { externalLinkAttrs } from "#lib/utils.js";

  let {
    year,
    copy,
    links,
  }: {
    year: number;
    copy: FooterResolvedCopy;
    links: MarketingFooterLinks;
  } = $props();

  const brand = SITE.name.toLowerCase();

  function column(title: string, items: FooterLink[]): FooterColumn {
    return { title, links: items.map((item) => ({ label: item.label, href: publicHref(item.href) })) };
  }

  const columns = $derived(
    [
      column(copy.productHeading, links.product),
      column(copy.companyHeading, links.company),
      column(copy.legalHeading, links.legal),
    ].filter((c) => c.links.length > 0),
  );

  const credit = "text-foreground-secondary underline underline-offset-2 hover:text-foreground";
</script>

<footer class="border-t border-border bg-surface">
  <div class="mx-auto flex w-full max-w-[1200px] flex-col gap-12 px-6 pt-12 pb-12">
    <div class="grid gap-12 md:grid-cols-[minmax(0,1.6fr)_minmax(0,3fr)]">
      <div class="flex flex-col gap-4">
        <div class="flex items-center gap-3">
          <span
            class="flex size-8 items-center justify-center rounded-control bg-primary text-primary-foreground"
            aria-hidden="true"><BrandMark class="size-6" /></span
          >
          <span class="text-lede font-semibold text-foreground"
            >{brand.slice(0, 4)}<span class="text-primary">{brand.slice(4)}</span></span
          >
        </div>
        <p class="max-w-[34ch] text-body text-foreground-secondary">{copy.blurb}</p>
        <FooterSocials />
      </div>
      <FooterColumns {columns} linkClass="text-body" />
    </div>

    <FooterFamily title={copy.family} class="border-t border-border pt-6" />

    <p class="text-body text-muted-foreground">
      © {year} {brand}. {copy.builtBy}
      <a class={credit} href={SITE.makerUrl} {...externalLinkAttrs(SITE.makerUrl)}>oxlabs.dev</a>
      &
      <a class={credit} href={SITE.ownerUrl} {...externalLinkAttrs(SITE.ownerUrl, { me: true })}
        >{SITE.owner}</a
      >
    </p>
  </div>
</footer>
