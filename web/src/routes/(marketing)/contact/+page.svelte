<script lang="ts">
  import { ContactPage, type ContactPageData } from "@hmziqrs/brand-svelte";
  import { page } from "$app/state";
  import { Seo } from "#lib/components/index.js";
  import { SITE } from "#lib/config/site.js";
  import { resolveContactCopy } from "#lib/i18n/contact-copy.js";
  import { marketingLocaleFromPath } from "#lib/i18n/marketing-copy.js";

  const locale = $derived(marketingLocaleFromPath(page.url.pathname));
  const copy = $derived(resolveContactCopy(locale));

  const HANDLE = "easyquranfyi";
  const X_URL = `https://x.com/${HANDLE}`;

  const contactData: ContactPageData = $derived({
    title: copy.heading,
    paragraphs: [copy.intro],
    channels: [
      {
        name: copy.xTitle,
        href: X_URL,
        value: `@${HANDLE}`,
        platform: "x",
        external: true,
        primary: true,
      },
      {
        name: copy.emailTitle,
        href: `mailto:${SITE.contactEmail}`,
        value: SITE.contactEmail,
        platform: "mail",
        copyText: SITE.contactEmail,
      },
    ],
    elsewhere: [
      { label: "Instagram", href: `https://instagram.com/${HANDLE}`, platform: "instagram" },
      { label: "X", href: X_URL, platform: "x" },
      { label: "Facebook", href: `https://facebook.com/${HANDLE}`, platform: "facebook" },
      { label: "TikTok", href: `https://tiktok.com/@${HANDLE}`, platform: "tiktok" },
      { label: "Threads", href: `https://threads.net/@${HANDLE}`, platform: "threads" },
      { label: "Bluesky", href: "https://bsky.app/profile/easyquran.fyi", platform: "bluesky" },
    ],
  });
</script>

<Seo
  path="/contact"
  schemaSubtype="ContactPage"
  title={copy.seo.title}
  description={copy.seo.description}
  inLanguage={locale}
/>

<ContactPage data={contactData} class="pt-12 pb-16 md:pt-24" />
