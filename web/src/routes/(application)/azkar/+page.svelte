<script lang="ts">
  import IconTile from "@hmziqrs/brand-svelte/components/icon-tile.svelte";
  import OutlineCard from "@hmziqrs/brand-svelte/blocks/site/outline-card.svelte";
  import PageIntro from "@hmziqrs/brand-svelte/blocks/site/page-intro.svelte";
  import { Icon, Seo } from "#lib/components/index.js";
  import type { IconName } from "#lib/components/icon/icons.js";
  import { resumeCtxFor, snippetPathFor } from "#lib/data/quran.js";
  import {
    SNIPPET_INDEX_DESCRIPTION,
    SNIPPET_INDEX_TITLE,
    SNIPPET_KIND_LABELS,
    type SnippetKind,
    type SnippetRef,
    type SnippetText,
  } from "#lib/data/snippets.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { localizeHref } from "#lib/paraglide/runtime.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { reader } from "#lib/stores/reader.svelte.js";
  import ReaderShell from "../_reader/ReaderShell.svelte";

  let { data } = $props();

  const copy = getReaderUiCopy();
  const ctx = $derived(resumeCtxFor(reader.lastRead, { kind: "arabic" }));

  const KIND_ICON = {
    essential: "book",
    azkar: "sun",
    dua: "moon",
  } satisfies Record<SnippetKind, IconName>;

  function localized(text: SnippetText): string {
    if (copy.locale === "ar") return text.ar;
    return text.en;
  }

  function detailHref(slug: string): string {
    const localizedSlugPath = localizeHref(snippetPathFor(ctx, slug));
    return publicHref(`/${localizedSlugPath.slice(1)}`);
  }

  function refsLabel(refs: readonly SnippetRef[]): string {
    return refs
      .map((ref) =>
        ref.ayahStart === ref.ayahEnd
          ? `${ref.surah}:${ref.ayahStart}`
          : `${ref.surah}:${ref.ayahStart}-${ref.ayahEnd}`,
      )
      .join(" · ");
  }

  const title = $derived(localized(SNIPPET_INDEX_TITLE));
  const description = $derived(localized(SNIPPET_INDEX_DESCRIPTION));
</script>

<Seo path="/azkar" {title} {description} includeTextVariants={false} />

<ReaderShell textTools={false}>
  {#snippet header()}
    <span class="truncate text-sm font-medium text-muted-foreground">{title}</span>
  {/snippet}

  <div class="flex flex-col gap-12 py-6">
    <PageIntro {title} size="headline" />

    {#each data.groups as group (group.kind)}
      {#if group.snippets.length > 0}
        <section class="flex flex-col gap-4" aria-labelledby="azkar-kind-{group.kind}">
          <div class="flex items-baseline justify-between gap-4">
            <h2
              id="azkar-kind-{group.kind}"
              class="text-sm font-medium text-muted-foreground"
            >
              {localized(SNIPPET_KIND_LABELS[group.kind])}
            </h2>
            <span class="text-xs text-muted-foreground tabular-nums">
              {group.snippets.length}
            </span>
          </div>

          <ul class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
            {#each group.snippets as snippet (snippet.slug)}
              <li>
                <OutlineCard
                  href={detailHref(snippet.slug)}
                  data-session-origin="snippet"
                  data-sveltekit-preload-data="hover"
                  class="group h-full justify-between gap-4"
                >
                  <div class="flex items-center justify-between gap-3">
                    <IconTile tone="brand">
                      <Icon name={KIND_ICON[group.kind]} size={18} />
                    </IconTile>
                    {#if copy.locale !== "ar"}
                      <span
                        lang="ar"
                        dir="rtl"
                        class="shrink-0 text-xl text-muted-foreground transition-colors group-hover:text-foreground"
                        style="font-family: var(--font-arabic)"
                      >
                        {snippet.title.ar}
                      </span>
                    {:else}
                      <Icon
                        name="arrow-right"
                        size={16}
                        class="text-muted-foreground transition-colors group-hover:text-foreground"
                      />
                    {/if}
                  </div>

                  <div class="flex flex-col gap-1">
                    <h3 class="text-lg font-medium text-foreground">
                      {localized(snippet.title)}
                    </h3>
                    <p class="text-sm text-muted-foreground">
                      {localized(snippet.description)}
                    </p>
                  </div>

                  <div
                    class="flex items-center justify-between gap-2 text-xs text-muted-foreground tabular-nums"
                  >
                    <span>{refsLabel(snippet.refs)}</span>
                    <Icon
                      name="arrow-right"
                      size={14}
                      class="shrink-0 transition-colors group-hover:text-foreground"
                    />
                  </div>
                </OutlineCard>
              </li>
            {/each}
          </ul>
        </section>
      {/if}
    {/each}
  </div>
</ReaderShell>
