<script lang="ts">
  import ReleaseTimelinePage from "@hmziqrs/brand-svelte/blocks/content/release-timeline-page.svelte";
  import { Seo } from "#lib/components/index.js";
  import { baseEnglishPageCopy } from "#lib/i18n/base-english-copy.js";

  let { data } = $props();

  const copy = baseEnglishPageCopy("changelog");
</script>

<Seo path="/changelog" title={copy.label} description={copy.description} />

<ReleaseTimelinePage {...data.changelog} title={copy.label} anchors class="pt-12 pb-16 md:pt-24 md:pb-24" />
