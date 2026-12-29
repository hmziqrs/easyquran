<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import PagerLink from "@hmziqrs/brand-svelte/components/pager-link.svelte";
  import Tag from "@hmziqrs/brand-svelte/components/tag.svelte";
  import { toast } from "svelte-sonner";
  import { Seo } from "#lib/components/index.js";
  import { Icon } from "#lib/components/icon/index.js";
  import { Button } from "@hmziqrs/brand-svelte/ui/button";
  import { bookmarks } from "#lib/bookmarks/store.svelte.js";
  import { resumeCtxFor, snippetPath, surahAyahRevealPathFor } from "#lib/data/quran.js";
  import { QuranScript } from "#lib/data/quran-types.js";
  import type { QuranData } from "#lib/data/quran-data.js";
  import { loadQuranData, peekQuranData } from "#lib/data/quran-data-client.js";
  import { TRANSLATION_CATALOGUE, TRANSLATION_CATALOGUE_BY_ID } from "#lib/quran/catalogue.js";
  import {
    SNIPPET_INDEX_TITLE,
    SNIPPET_KIND_LABELS,
    SNIPPET_TIMING_LABELS,
    snippetForSlug,
    type SnippetText,
  } from "#lib/data/snippets.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { readerHrefFor } from "#lib/i18n/reader.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { reader } from "#lib/stores/reader.svelte.js";
  import { readingText } from "#lib/stores/reading-text.svelte.js";
  import { stackedTranslations } from "#lib/stores/stacked-translations.svelte.js";
  import { readingFlowId } from "#lib/reader/reading-flow.js";
  import {
    reader_cards_translation_offer,
    reader_cards_translation_update,
    reader_cards_updated,
  } from "#lib/i18n/m/reader.js";
  import { homeCards, type SnippetCard } from "#lib/home/cards.svelte.js";
  import { boundCardFor } from "#lib/home/next-zikr.js";
  import type { ShareVerse } from "#lib/stores/reader-share.svelte.js";
  import { revealVerseMarker, trackReaderThread } from "#lib/sessions/reader-thread.svelte.js";
  import type { ReadingThread } from "#lib/sessions/schema.js";
  import ReaderShell from "#src/routes/(application)/_reader/ReaderShell.svelte";
  import VerseRow from "#src/routes/(application)/_reader/VerseRow.svelte";
  import {
    createStackedTranslations,
    erroredFor,
    loadingFor,
    stackedFor,
    type StackedController,
  } from "#src/routes/(application)/_reader/stacked-translations.svelte.js";
  import { ayahIndexValidator } from "#src/routes/(application)/_reader/range-validate.js";
  import AddCardInline from "./AddCardInline.svelte";
  import RecitePanel from "./RecitePanel.svelte";
  import type { SnippetRefGroup } from "./+page.server";

  let { data } = $props();

  const copy = getReaderUiCopy();
  const locale = copy.locale;
  const msgOptions = { locale };
  const ctx = $derived(resumeCtxFor(reader.lastRead, { kind: "arabic" }));

  function localized(text: SnippetText): string {
    if (locale === "ar") return text.ar;
    return text.en;
  }

  function kindLabel(): string {
    return localized(SNIPPET_KIND_LABELS[data.kind]);
  }

  function readerHref(group: SnippetRefGroup): string {
    const surah = { slug: group.slug, num: group.surah };
    return publicHref(readerHrefFor(locale, surahAyahRevealPathFor(ctx, surah, group.ayahStart)));
  }

  function extentLabel(group: SnippetRefGroup): string {
    if (group.ayahStart === group.ayahEnd) return `${group.surah}:${group.ayahStart}`;
    return `${group.surah}:${group.ayahStart}-${group.ayahEnd}`;
  }

  const title = $derived(localized(data.title));
  const description = $derived(localized(data.description));
  const canonicalPath = $derived(snippetPath(data.slug));
  const snippetMeta = $derived(snippetForSlug(data.slug));

  let mounted = $state(false);
  let enteredThread = $state<ReadingThread | null>(null);
  let createdCardId = $state<string | null>(null);
  const boundCard = $derived(
    mounted ? boundCardFor(enteredThread, homeCards.list, data.slug) : null,
  );
  const createdCard = $derived(
    mounted && createdCardId !== null
      ? (homeCards.list.find(
          (card): card is SnippetCard =>
            card.id === createdCardId && card.kind === "snippet" && card.slug === data.slug,
        ) ?? null)
      : null,
  );
  const matchedCard = $derived(
    mounted
      ? (boundCard ??
        createdCard ??
        homeCards.list.find(
          (card): card is SnippetCard => card.kind === "snippet" && card.slug === data.slug,
        ) ??
        null)
      : null,
  );

  function effectiveSourceId(): string | null {
    return stackedTranslations.enabled ? (stackedTranslations.ids[0] ?? null) : null;
  }

  const OFFER_TOAST_ID = "azkar-card-translation-offer";
  function onStackChanged(): void {
    const card = matchedCard;
    if (card === null) return;
    const effective = effectiveSourceId();
    if (effective === card.sourceId) return;
    toast(reader_cards_translation_offer(undefined, msgOptions), {
      id: OFFER_TOAST_ID,
      duration: 12000,
      action: {
        label: reader_cards_translation_update(undefined, msgOptions),
        onClick: () => {
          homeCards.setSource(card.id, effective);
          toast(reader_cards_updated(undefined, msgOptions), { duration: 4000 });
        },
      },
    });
  }

  let quranData = $state.raw<QuranData | undefined>(peekQuranData());
  let controllers = $state.raw<StackedController[]>([]);

  onMount(() => {
    mounted = true;
    homeCards.hydrate();
    if (peekQuranData() === undefined) {
      void loadQuranData().then(
        (loaded) => {
          quranData = loaded;
        },
        () => undefined,
      );
    }
  });

  $effect(() => {
    const loaded = quranData;
    if (loaded === undefined) return;
    controllers = data.refs.map((group) => {
      const start = loaded.globalIndexOf(group.surah, group.ayahStart);
      const end = loaded.globalIndexOf(group.surah, group.ayahEnd);
      const from = start ?? 0;
      const to = end ?? 0;
      return createStackedTranslations({
        from: () => from,
        to: () => to,
        validator: () => ayahIndexValidator(loaded),
        routeSourceId: () => null,
        catalogue: () => TRANSLATION_CATALOGUE,
        routeKey: () => data.slug,
      });
    });
  });

  $effect(() => {
    for (const controller of controllers) controller.sync();
  });

  const flowId = $derived(
    reader.isReadingMode
      ? readingFlowId(readingText.text, readingText.translationId, null, null, stackedTranslations.ids)
      : null,
  );
  const flowFromStack = $derived(flowId !== null && stackedTranslations.ids.includes(flowId));
  const readingFetchIds = $derived(flowId !== null && flowFromStack === false ? [flowId] : []);

  interface FlowRange {
    from: number;
    to: number;
  }

  function flowRange(): FlowRange {
    const loaded = quranData;
    if (loaded === undefined) return { from: 0, to: 0 };
    let from = Number.MAX_SAFE_INTEGER;
    let to = 0;
    for (const group of data.refs) {
      const start = loaded.globalIndexOf(group.surah, group.ayahStart);
      const end = loaded.globalIndexOf(group.surah, group.ayahEnd);
      if (start !== undefined && start < from) from = start;
      if (end !== undefined && end > to) to = end;
    }
    return to > 0 ? { from, to } : { from: 0, to: 0 };
  }
  const readingController = createStackedTranslations({
    from: () => flowRange().from,
    to: () => flowRange().to,
    validator: () => (quranData ? ayahIndexValidator(quranData) : null),
    routeSourceId: () => null,
    catalogue: () => TRANSLATION_CATALOGUE,
    routeKey: () => data.slug,
    ids: () => readingFetchIds,
  });
  $effect(() => readingController.sync());
  onDestroy(() => readingController.dispose());

  const flowEntry = $derived(
    flowId === null ? undefined : TRANSLATION_CATALOGUE_BY_ID.get(flowId),
  );

  interface RowView {
    text: string;
    isTranslation: boolean | undefined;
    pending: boolean;
  }

  function rowView(row: SnippetRefGroup["ayahs"][number]): RowView {
    if (reader.isReadingMode && flowId !== null) {
      const flowed = flowText(row.key);
      return { text: flowed ?? "", isTranslation: true, pending: flowed === null };
    }
    return { text: row.text, isTranslation: undefined, pending: false };
  }

  function flowText(key: string): string | null {
    for (const controller of controllers) {
      const fromStack = stackedFor(controller.state, key).find((t) => t.sourceId === flowId);
      if (fromStack) return fromStack.text;
    }
    return stackedFor(readingController.state, key).find((t) => t.sourceId === flowId)?.text ?? null;
  }

  onDestroy(() => {
    for (const controller of controllers) controller.dispose();
  });

  const rangeBookmarkable = $derived(data.refs.length > 0);

  trackReaderThread({
    key: () => data.slug,
    target: () => {
      const first = data.refs[0];
      const last = data.refs.at(-1);
      if (first === undefined || last === undefined) return null;
      return {
        scope: `snippet:${data.slug}`,
        surah: first.surah,
        ayah: first.ayahStart,
        exact: false,
        boundEnd: `${last.surah}:${last.ayahEnd}`,
        sourceId: null,
      };
    },
    onEnter: (thread) => {
      enteredThread = thread;
    },
    onResume: (thread) => void revealVerseMarker(thread.surah, thread.ayah),
  });
  const allRefsMarked = $derived(
    data.refs.every((group) =>
      bookmarks.isRangeMarked(group.surah, group.ayahStart, group.surah, group.ayahEnd),
    ),
  );

  function onBookmarkRange(): void {
    if (!rangeBookmarkable) return;
    for (const group of data.refs) {
      const marked = bookmarks.isRangeMarked(
        group.surah,
        group.ayahStart,
        group.surah,
        group.ayahEnd,
      );
      if (allRefsMarked || !marked) {
        bookmarks.toggleRange(group.surah, group.ayahStart, group.surah, group.ayahEnd);
      }
    }
  }

  const FEEDBACK_MS = 4000;
  let shareNote = $state("");
  let shareTimer: ReturnType<typeof setTimeout> | null = null;

  function flashShareNote(message: string): void {
    shareNote = message;
    if (shareTimer) clearTimeout(shareTimer);
    shareTimer = setTimeout(() => (shareNote = ""), FEEDBACK_MS);
  }

  async function onShareRange(): Promise<void> {
    const verses: ShareVerse[] = [];
    for (const group of data.refs) {
      for (const row of group.ayahs) verses.push({ key: row.key, text: row.text });
    }
    const first = verses[0];
    const last = verses[verses.length - 1];
    if (first === undefined || last === undefined) return;
    const result = await reader.shareRange(first.key, last.key, verses);
    if (result === "copied") {
      flashShareNote(copy.verse.copied);
      return;
    }
    if (result === "link-copied") flashShareNote(copy.verse.shareFailed);
    else if (result === "failed") flashShareNote(copy.verse.shareUnavailable);
  }

  onDestroy(() => {
    if (shareTimer) clearTimeout(shareTimer);
  });
</script>

<Seo path={canonicalPath} {title} {description} includeTextVariants={false} />

<ReaderShell textTools {onStackChanged}>
  {#snippet header()}
    <span class="truncate text-sm font-medium text-foreground-secondary">{title}</span>
    <Tag tone="brand" class="ms-auto shrink-0">{kindLabel()}</Tag>
  {/snippet}

  <div class="flex flex-col gap-8 py-6">
    <div class="flex max-w-[46rem] flex-col gap-6">
      <PagerLink
        kind="prev"
        href={publicHref(readerHrefFor(locale, "/azkar"))}
        label={localized(SNIPPET_INDEX_TITLE)}
      />

      <header class="flex flex-col gap-3">
        <h1 class="text-headline font-medium text-foreground">{title}</h1>
        <p class="text-base text-muted-foreground">{description}</p>
        {#if snippetMeta && (snippetMeta.isCombo || (snippetMeta.count && snippetMeta.count > 1) || (snippetMeta.timing && snippetMeta.timing.length > 0))}
          <div class="flex flex-wrap items-center gap-2">
            {#if snippetMeta.isCombo}
              <Tag tone="brand">{locale === "ar" ? "مجموعة" : "Combo"}</Tag>
            {/if}
            {#if snippetMeta.count && snippetMeta.count > 1}
              <Tag class="border border-border bg-transparent text-muted-foreground tabular-nums">
                {snippetMeta.count}×
              </Tag>
            {/if}
            {#each snippetMeta.timing ?? [] as slot (slot)}
              <Tag class="border border-border bg-transparent text-muted-foreground">
                {localized(SNIPPET_TIMING_LABELS[slot])}
              </Tag>
            {/each}
          </div>
        {/if}
        {#if snippetMeta?.countNote}
          <p class="text-sm text-foreground-secondary">{localized(snippetMeta.countNote)}</p>
        {/if}
        {#if snippetMeta?.source}
          <p class="text-xs text-muted-foreground">{localized(snippetMeta.source)}</p>
        {/if}
        <div class="flex flex-wrap items-center gap-2 pt-1">
          {#if rangeBookmarkable}
            <Button
              type="button"
              variant="secondary"
              size="sm"
              aria-pressed={allRefsMarked}
              class={allRefsMarked ? "border-primary/50 text-brand-ink" : undefined}
              onclick={onBookmarkRange}
            >
              <Icon name={allRefsMarked ? "bookmark-fill" : "bookmark"} size={14} />
              {copy.verse.bookmarkRange}
            </Button>
          {/if}
          <Button type="button" variant="secondary" size="sm" onclick={onShareRange}>
            <Icon name="share" size={14} />
            {copy.verse.share}
          </Button>
          {#if shareNote}
            <span role="status" class="text-xs text-muted-foreground">{shareNote}</span>
          {/if}
        </div>
      </header>

      {#if mounted}
        {#if matchedCard !== null}
          {#key matchedCard.id}
            <RecitePanel card={matchedCard} {quranData} />
          {/key}
        {:else}
          <AddCardInline
            slug={data.slug}
            getSourceId={effectiveSourceId}
            onAdded={(id) => {
              createdCardId = id;
            }}
          />
        {/if}
      {/if}
    </div>

    {#each data.refs as group, gi (`${group.surah}:${group.ayahStart}`)}
      {const controller = $derived(controllers[gi])}
      <section aria-labelledby="snippet-ref-{group.surah}-{group.ayahStart}">
        <div class="flex items-center justify-between gap-3 border-b border-reader-divider py-3">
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

        <div data-source-kind={reader.isReadingMode && flowId !== null ? "translation" : "arabic"}>
          <ol class="ayah-list flex list-none flex-col p-0">
            {#each group.ayahs as row (row.key)}
              {const view = $derived(rowView(row))}
              <VerseRow
                text={view.text}
                n={row.ayah}
                vKey={row.key}
                isTranslation={view.isTranslation}
                translationLang={flowEntry?.languageCode}
                translationDirection={flowEntry?.direction}
                translationName={flowEntry?.name ?? undefined}
                translationSourceId={flowId ?? undefined}
                pending={view.pending}
                script={QuranScript.Uthmani}
                stacked={controller === undefined
                  ? []
                  : stackedFor(controller.state, row.key)}
                stackedPending={controller === undefined
                  ? []
                  : loadingFor(controller.state, row.key)}
                stackedErrored={controller === undefined
                  ? []
                  : erroredFor(controller.state, row.key)}
                stackedErrorLabel={copy.stacked.error}
              />
            {/each}
          </ol>
        </div>
      </section>
    {/each}
  </div>
</ReaderShell>
