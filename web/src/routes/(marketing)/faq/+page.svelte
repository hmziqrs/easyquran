<script lang="ts">
  import FaqPage from "@hmziqrs/brand-svelte/blocks/content/faq-page.svelte";
  import type { FaqPageData } from "@hmziqrs/brand-core/faq-search";
  import type { FaqPageLabels } from "@hmziqrs/brand-core/props";
  import { page } from "$app/state";
  import { Seo } from "#lib/components/index.js";
  import { resolveFaqCopy } from "#lib/i18n/faq-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";

  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const copy = $derived(resolveFaqCopy(locale));

  function formatFaqCount(count: number, lang: "en" | "ar"): string {
    const rule = new Intl.PluralRules(lang).select(count);
    if (lang === "ar") {
      if (rule === "zero") return "لا أسئلة";
      if (rule === "one") return "سؤال واحد";
      if (rule === "two") return "سؤالان";
      if (rule === "few") return `${count} أسئلة`;
      if (rule === "many") return `${count} سؤالًا`;
      return `${count} سؤال`;
    }
    return rule === "one" ? `${count} question` : `${count} questions`;
  }

  function formatTopicCount(count: number, lang: "en" | "ar"): string {
    const rule = new Intl.PluralRules(lang).select(count);
    if (lang === "ar") {
      if (rule === "zero") return "لا مواضيع";
      if (rule === "one") return "موضوع واحد";
      if (rule === "two") return "موضوعان";
      if (rule === "few") return `${count} مواضيع`;
      if (rule === "many") return `${count} موضوعًا`;
      return `${count} موضوع`;
    }
    return rule === "one" ? `${count} topic` : `${count} topics`;
  }

  function formatShownOf(shown: string, total: number, lang: "en" | "ar"): string {
    const rule = new Intl.PluralRules(lang).select(total);
    if (lang === "ar") {
      if (rule === "two") return `${shown} من أصل ${total} سؤالين`;
      if (rule === "few") return `${shown} من أصل ${total} أسئلة`;
      if (rule === "many") return `${shown} من أصل ${total} سؤالًا`;
      return `${shown} من أصل ${total} سؤال`;
    }
    return rule === "one" ? `${shown} of ${total} question` : `${shown} of ${total} questions`;
  }

  const faqData: FaqPageData = $derived({
    intro: {
      reviewed: "2026-12-20",
      title: [copy.heading, ""],
      close: {
        title: copy.missingPrompt,
        primary: {
          label: copy.missingLink,
          href: publicHref("/contact"),
        },
      },
    },
    entries: copy.entries.map((entry) => ({
      id: entry.id,
      topic: copy.eyebrow,
      q: entry.q,
      blocks: [["p", entry.a]],
    })),
  });

  const faqLabels: FaqPageLabels = $derived(
    locale === "ar"
      ? {
          search: "ابحث في الأسئلة",
          topics: "المواضيع",
          reviewed: "رُوجعت",
          empty: "لا توجد أسئلة مطابقة",
          emptyEnd: "جرّب كلمة أخرى.",
          summary: `${formatFaqCount(copy.entries.length, "ar")} · ${formatTopicCount(1, "ar")}`,
          shownOf: (shown) => formatShownOf(shown, copy.entries.length, "ar"),
        }
      : {
          search: "Search questions",
          topics: "Topics",
          reviewed: "Reviewed",
          empty: "No questions match",
          emptyEnd: "Try another word.",
          summary: `${formatFaqCount(copy.entries.length, "en")} · ${formatTopicCount(1, "en")}`,
          shownOf: (shown) => formatShownOf(shown, copy.entries.length, "en"),
        },
  );
</script>

<Seo
  path="/faq"
  faq={copy.entries}
  title={copy.seo.title}
  description={copy.seo.description}
  inLanguage={locale}
/>

<FaqPage data={faqData} labels={faqLabels} class="pt-12 pb-16 md:pt-24" />
