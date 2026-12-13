<script lang="ts">
  import { page } from "$app/state";
  import { Seo } from "#lib/components/index.js";
  import { globalPagePathFor, type SurahRouteContext } from "#lib/data/quran.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { readerHrefFor } from "#lib/i18n/reader.js";
  import ReaderShell from "../../../../../_reader/ReaderShell.svelte";
  import RangeReader from "../../../../../_reader/RangeReader.svelte";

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
  const canonicalPath = $derived(globalPagePathFor(ctx, data.index));
  const canonicalPublicPath = $derived(readerHrefFor("en", canonicalPath));
  const currentPublicPath = $derived(readerHrefFor(copy.locale, canonicalPath));
  const extent = $derived(`${data.first} – ${data.last}`);
  const seoTitle = $derived(copy.seo.pageTitle(data.index, data.first, data.last));
  const seoDescription = $derived(
    copy.seo.translationPageDescription(data.index, data.first, data.last),
  );
  const contentLanguage = $derived(page.params.lang ?? "en");
  const pending = $derived(data.ayahs.length === 0);
</script>


<Seo
  path={canonicalPublicPath}
  title={seoTitle}
  description={seoDescription}
  includeTextVariants
  includePlainVariant={false}
  inLanguage={contentLanguage}
  noindex={pending}
  crumbs={[
    { name: copy.seo.home, href: "/" },
    { name: copy.range.item("page", data.index), href: currentPublicPath },
  ]}
/>

<ReaderShell position={{ globalPage: data.index, juz: data.juz, hizb: data.hizb }}>
  {#snippet header()}
    <h1 class="text-sm font-medium text-foreground-secondary">{copy.range.item("page", data.index)}</h1>
    <span class="ms-auto hidden text-[12.5px] text-muted-foreground sm:inline">{extent}</span>
  {/snippet}
  <RangeReader {data} />
</ReaderShell>
