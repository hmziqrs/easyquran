<script lang="ts">
  import { page } from "$app/state";
  import { Page, PageHeader, Seo } from "#lib/components/index.js";
  import { SITE } from "#lib/config/site.js";
  import { resolveAboutCopy } from "#lib/i18n/about-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { externalLinkAttrs } from "#lib/utils.js";

  let { data } = $props();

  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const copy = $derived(resolveAboutCopy(locale, data.counts));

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
  const sourceGroups = $derived([
    { id: "arabic", label: copy.sourcesArabic, sources: ARABIC_SOURCES },
    { id: "translations", label: copy.sourcesTranslations, sources: TRANSLATION_SOURCES },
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

<Page>
  <div class="flex flex-col gap-4">
    <PageHeader title={copy.heading} lede={copy.intro} />
    <ul class="flex flex-col gap-3 text-body text-foreground-secondary">
      {#each copy.features as feature (feature.id)}
        <li class="flex gap-3">
          <span class="mt-2 size-1 flex-none rounded-full bg-border-strong" aria-hidden="true"
          ></span>
          <span>{feature.body}</span>
        </li>
      {/each}
    </ul>
  </div>

  <section class="flex flex-col gap-3 border-t border-border pt-8">
    <h2 class="text-lg font-medium text-foreground">{copy.sourcesHeading}</h2>
    <dl class="flex flex-col gap-2 text-body">
      {#each sourceGroups as group (group.id)}
        <div class="flex flex-col gap-1 sm:flex-row sm:gap-4">
          <dt class="flex-none text-muted-foreground sm:w-32">{group.label}</dt>
          <dd>
            <ul class="flex flex-wrap gap-x-4 gap-y-1 text-foreground-secondary">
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
          </dd>
        </div>
      {/each}
    </dl>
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
</Page>
