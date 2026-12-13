<script lang="ts">
  import { FaqDocument, type FaqDocumentData } from "@hmziqrs/brand-svelte";
  import { page } from "$app/state";
  import { Seo } from "#lib/components/index.js";
  import { resolveFaqCopy } from "#lib/i18n/faq-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";

  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const copy = $derived(resolveFaqCopy(locale));

  const faqData: FaqDocumentData = $derived({
    title: copy.heading,
    entries: copy.entries,
    closing: [["p", `${copy.missingPrompt} [${copy.missingLink}](${publicHref("/contact")}).`]],
  });
</script>

<Seo
  path="/faq"
  faq={copy.entries}
  title={copy.seo.title}
  description={copy.seo.description}
  inLanguage={locale}
/>

<FaqDocument data={faqData} class="pt-12 pb-16 md:pt-24" />
