<script lang="ts">
  import { IndexTabs, type IndexTab, type IndexTabId } from "#lib/components/nav/index.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { readerHrefFor, yoursPageHref } from "#lib/i18n/reader.js";
  import { publicHref } from "#lib/i18n/public-href.js";

  let { active, count }: { active: IndexTabId; count?: string } = $props();

  const copy = getReaderUiCopy();

  const tabs: readonly IndexTab[] = [
    { id: "surah", label: copy.index.surahsTitle, href: publicHref(readerHrefFor(copy.locale, "/surah")) },
    { id: "juz", label: copy.index.juzTitle, href: publicHref(readerHrefFor(copy.locale, "/juz")) },
    { id: "pages", label: copy.index.pagesTitle, href: publicHref(readerHrefFor(copy.locale, "/pages")) },
    { id: "yours", label: copy.index.yoursTitle, href: publicHref(yoursPageHref()) },
  ];
</script>

<IndexTabs {tabs} {active} {count} label={copy.sidebar.browseLabel} class="h-14 flex-1 border-b-0" />
