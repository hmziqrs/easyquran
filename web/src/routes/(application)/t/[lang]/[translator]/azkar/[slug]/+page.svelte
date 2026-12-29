<script lang="ts">
  import { page } from "$app/state";
  import PagerLink from "@hmziqrs/brand-svelte/components/pager-link.svelte";
  import Tag from "@hmziqrs/brand-svelte/components/tag.svelte";
  import { Icon, Seo } from "#lib/components/index.js";
  import {
    snippetPathFor,
    surahAyahPathFor,
    toArabicDigits,
    translationIdFromSegments,
    type SurahRouteContext,
  } from "#lib/data/quran.js";
  import {
    SNIPPET_INDEX_TITLE,
    SNIPPET_KIND_LABELS,
    type SnippetText,
  } from "#lib/data/snippets.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { readerHrefFor } from "#lib/i18n/reader.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import ReaderShell from "#src/routes/(application)/_reader/ReaderShell.svelte";
  import TranslationText from "#src/routes/(application)/_reader/TranslationText.svelte";
  import { revealVerseMarker, trackReaderThread } from "#lib/sessions/reader-thread.svelte.js";
  import type { TranslatedSnippetRefGroup } from "./+page.server";

  let { data } = $props();

  const copy = getReaderUiCopy();
  const ctx = $derived.by<SurahRouteContext>(() => {
    const lang = page.params.lang;
    const translator = page.params.translator;
    if (lang !== undefined && translator !== undefined) {
      return { kind: "translation", lang, translator };
    }
    return { kind: "arabic" };
  });

  function localized(text: SnippetText): string {
    if (copy.locale === "ar") return text.ar;
    return text.en;
  }

  function kindLabel(): string {
    return localized(SNIPPET_KIND_LABELS[data.snippet.kind]);
  }

  function readerHref(group: TranslatedSnippetRefGroup): string {
    const surah = { slug: group.slug, num: group.surah };
    return publicHref(readerHrefFor(copy.locale, surahAyahPathFor(ctx, surah, group.ayahStart)));
  }

  function extentLabel(group: TranslatedSnippetRefGroup): string {
    if (group.ayahStart === group.ayahEnd) return `${group.surah}:${group.ayahStart}`;
    return `${group.surah}:${group.ayahStart}-${group.ayahEnd}`;
  }

  const title = $derived(localized(data.snippet.title));
  const description = $derived(localized(data.snippet.description));
  const canonicalPath = $derived(snippetPathFor(ctx, data.snippet.slug));
  const canonicalPublicPath = $derived(readerHrefFor("en", canonicalPath));
  const currentPublicPath = $derived(readerHrefFor(copy.locale, canonicalPath));

  trackReaderThread({
    key: () => `${data.snippet.slug}:${page.params.lang}:${page.params.translator}`,
    target: () => {
      const first = data.groups[0];
      const last = data.groups.at(-1);
      if (first === undefined || last === undefined) return null;
      const lang = page.params.lang;
      const translator = page.params.translator;
      return {
        scope: `snippet:${data.snippet.slug}`,
        surah: first.surah,
        ayah: first.ayahStart,
        exact: false,
        boundEnd: `${last.surah}:${last.ayahEnd}`,
        sourceId: lang && translator ? translationIdFromSegments(lang, translator) : null,
      };
    },
    onResume: (thread) => void revealVerseMarker(thread.surah, thread.ayah),
  });
</script>

<Seo
  path={canonicalPublicPath}
  title="{title} — {data.translationName}"
  {description}
  includeTextVariants={false}
  inLanguage={data.languageCode}
  noindex={data.pending}
  crumbs={[
    { name: copy.seo.home, href: "/" },
    { name: title, href: currentPublicPath },
  ]}
/>

<ReaderShell textTools={false}>
  {#snippet header()}
    <span class="truncate text-sm font-medium text-foreground-secondary">{title}</span>
    <Tag tone="brand" class="ms-auto shrink-0">{kindLabel()}</Tag>
  {/snippet}

  <div class="mx-auto flex w-full max-w-[46rem] flex-col gap-8 py-6">
    <div class="flex flex-col gap-6">
      <PagerLink
        kind="prev"
        href={publicHref(readerHrefFor(copy.locale, "/azkar"))}
        label={localized(SNIPPET_INDEX_TITLE)}
      />

      <header class="flex flex-col gap-3">
        <h1 class="text-headline font-medium text-foreground">{title}</h1>
        <p class="text-base text-muted-foreground">{description}</p>
        <div class="pt-1">
          <Tag>{data.translationName}</Tag>
        </div>
      </header>
    </div>

    {#each data.groups as group (`${group.surah}:${group.ayahStart}`)}
      <section class="flex flex-col gap-6" aria-labelledby="snippet-ref-{group.surah}-{group.ayahStart}">
        <div
          class="flex flex-wrap items-baseline justify-between gap-3 border-b border-reader-divider py-3"
        >
          <h2 id="snippet-ref-{group.surah}-{group.ayahStart}" class="text-sm font-medium text-foreground">
            {group.name}
            <span lang="ar" dir="rtl" class="ms-2 text-base text-muted-foreground" style="font-family: var(--font-arabic)">
              {group.arabicName}
            </span>
          </h2>
          <a
            href={readerHref(group)}
            class="inline-flex flex-none items-center gap-2 rounded-control text-sm font-medium text-brand-ink underline-offset-4 transition-colors hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
          >
            <span>{extentLabel(group)}</span>
            <Icon name="arrow-right" size={14} />
          </a>
        </div>

        <div class="flex flex-col gap-6">
          {#each group.rows as row (row.key)}
            <div
              class="flex flex-col gap-3 border-b border-reader-divider pb-6 last:border-b-0 last:pb-0"
              data-verse-anchor={row.key}
            >
              <p
                dir="rtl"
                lang="ar"
                class="text-headline text-quran-foreground"
                style="font-family: var(--font-arabic)"
              >
                {row.arabic}<span
                  class="ms-2 align-middle text-lg text-brand-ink"
                  style="font-family: var(--font-arabic)"
                  >﴿{toArabicDigits(row.ayah)}﴾</span
                >
              </p>
              {#if row.translation !== null}
                <p
                  dir={data.direction}
                  lang={data.languageCode}
                  class="text-base text-foreground-secondary"
                  style:font-family={data.direction === "rtl" ? "var(--font-arabic-ui)" : undefined}
                >
                  <TranslationText
                    text={row.translation}
                    sourceId={translationIdFromSegments(page.params.lang ?? "", page.params.translator ?? "")}
                    vKey={row.key}
                  />
                </p>
              {/if}
            </div>
          {/each}
        </div>
      </section>
    {/each}
  </div>
</ReaderShell>
