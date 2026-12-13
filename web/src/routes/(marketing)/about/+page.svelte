<script lang="ts">
  import { IconTile, OutlineCard, SitePage } from "@hmziqrs/brand-svelte";
  import { page } from "$app/state";
  import { Icon, Seo } from "#lib/components/index.js";
  import type { IconName } from "#lib/components/icon/icons.js";
  import { SITE } from "#lib/config/site.js";
  import { resolveAboutCopy } from "#lib/i18n/about-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { externalLinkAttrs } from "#lib/utils.js";

  let { data } = $props();

  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const copy = $derived(resolveAboutCopy(locale, data.counts));

  const FEATURE_ICONS: readonly IconName[] = ["book", "rows", "bookmark"];

  type Source = { name: string; href?: string };
  const ARABIC_SOURCES: Source[] = [
    { name: "Tanzil.net", href: SITE.tanzilUrl },
    { name: "quran.com", href: "https://quran.com" },
    { name: "Dar Al-Islam" },
    { name: "Naveed Ahmad" },
    { name: "Al Quran Cloud", href: "https://alquran.cloud" },
  ];
  const TRANSLATION_SOURCES: Source[] = [
    { name: "Tanzil.net", href: SITE.tanzilUrl },
    { name: "QuranEnc", href: "https://quranenc.com" },
    { name: "QUL (Tarteel)", href: "https://qul.tarteel.ai" },
  ];
  interface SourceGroup {
    readonly id: string;
    readonly label: string;
    readonly icon: IconName;
    readonly sources: readonly Source[];
  }

  const sourceGroups: readonly SourceGroup[] = $derived([
    { id: "arabic", label: copy.sourcesArabic, icon: "book", sources: ARABIC_SOURCES },
    {
      id: "translations",
      label: copy.sourcesTranslations,
      icon: "page",
      sources: TRANSLATION_SOURCES,
    },
  ]);

  const link = "text-foreground underline underline-offset-2 transition-colors hover:text-primary";
</script>

<Seo
  path="/about"
  schemaSubtype="AboutPage"
  title={copy.seo.title}
  description={copy.seo.description}
  inLanguage={locale}
/>

<SitePage title={copy.heading} class="pt-12 pb-16 md:pt-24">
  <div class="flex flex-col gap-12">
    <p class="max-w-[46rem] text-body text-foreground-secondary">{copy.intro}</p>

  <ul class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
    {#each copy.features as feature, i (feature.id)}
      <li>
        <OutlineCard class="h-full gap-4">
          <IconTile tone="brand">
            <Icon name={FEATURE_ICONS[i] ?? "book"} size={18} />
          </IconTile>
          <p class="text-body text-foreground-secondary">{feature.body}</p>
        </OutlineCard>
      </li>
    {/each}
  </ul>

  <section class="flex flex-col gap-4 border-t border-border pt-8">
    <h2 class="text-sm font-medium text-muted-foreground">{copy.sourcesHeading}</h2>
    <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
      {#each sourceGroups as group (group.id)}
        <OutlineCard class="gap-4">
          <div class="flex items-center gap-3">
            <IconTile tone="brand">
              <Icon name={group.icon} size={18} />
            </IconTile>
            <h3 class="text-lg font-medium text-foreground">{group.label}</h3>
          </div>
          <ul class="flex flex-wrap gap-x-4 gap-y-2 text-body text-foreground-secondary">
            {#each group.sources as source (source.name)}
              <li>
                {#if source.href}
                  <a class={link} href={source.href} {...externalLinkAttrs(source.href)}
                    >{source.name}</a
                  >
                {:else}
                  {source.name}
                {/if}
              </li>
            {/each}
          </ul>
        </OutlineCard>
      {/each}
    </div>
    <p class="text-sm text-muted-foreground">{copy.sourcesNote}</p>
  </section>

  <p class="border-t border-border pt-8 text-body text-foreground-secondary">
    {copy.creditProjectBy}
    <a class={link} href={SITE.ownerUrl} {...externalLinkAttrs(SITE.ownerUrl, { me: true })}
      >hmziq.rs</a
    >, {copy.creditBuiltBy}
    <a class={link} href={SITE.makerUrl} {...externalLinkAttrs(SITE.makerUrl, { me: true })}
      >oxlabs.dev</a
    >. <a class={link} href={publicHref("/contact")}>{copy.cta}</a>
  </p>
  </div>
</SitePage>
