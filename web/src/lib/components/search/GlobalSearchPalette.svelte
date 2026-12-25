<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { afterNavigate } from "$app/navigation";
  import { page } from "$app/state";
  import { routeContextFromParams, type SurahRouteContext } from "#lib/data/quran.js";
  import { uiDirection, type UiLocale } from "#lib/i18n/locales.js";
  import { getLocale } from "#lib/paraglide/runtime.js";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import {
    palette_group_actions,
    palette_group_jump_to,
    palette_group_quran_text,
    palette_group_ranges,
    palette_group_recent_queries,
    palette_group_sajdas,
    palette_group_site,
    palette_group_surahs,
    palette_group_translation_text,
    palette_try,
  } from "#lib/i18n/m/palette.js";
  import { commandPalette } from "#lib/stores/command-palette.svelte.js";
  import { reader } from "#lib/stores/reader.svelte.js";
  import { storageReport } from "#lib/stores/storage-report.svelte.js";
  import {
    createPaletteEngine,
    registerBuiltinPaletteSources,
    resolveHref,
    PaletteGroups,
    type PaletteEntry,
    type PaletteGroup,
  } from "#lib/search/palette/index.js";
  import Glass from "@hmziqrs/brand-svelte/components/glass.svelte";
  import * as Cmd from "@hmziqrs/brand-svelte/ui/command";
  import * as Dialog from "@hmziqrs/brand-svelte/ui/dialog";
  import { Kbd } from "@hmziqrs/brand-svelte/ui/kbd";
  import { Icon } from "#lib/components/icon/index.js";
  import { HighlightedArabic } from "#lib/components/text/index.js";
  import HighlightedText from "#lib/components/text/HighlightedText.svelte";
  import PaletteInput from "#lib/components/search/PaletteInput.svelte";

  registerBuiltinPaletteSources();

  const locale = getLocale() as UiLocale;
  const direction = uiDirection(locale);
  const routeContext = $derived<SurahRouteContext>(routeContextFromParams(page.params));

  const engine = createPaletteEngine({
    query: () => commandPalette.query,
    open: () => commandPalette.open,
    routeContext: () => routeContext,
  });

  const listId = $props.id();
  let selected = $state("");
  let inputEl = $state<HTMLInputElement | null>(null);

  onMount(() => {
    reader.hydrate();
    authState.hydrate();
    storageReport.hydrate();
  });

  afterNavigate(() => commandPalette.hide());

  $effect(() => {
    const el = inputEl;
    if (!commandPalette.open || !el) return;
    el.focus();
    const onFocusIn = (e: FocusEvent): void => {
      const target = e.target;
      if (target instanceof Node && el.closest("[data-slot=dialog-content]")?.contains(target)) {
        return;
      }
      el.focus();
    };
    document.addEventListener("focusin", onFocusIn);
    return () => document.removeEventListener("focusin", onFocusIn);
  });

  $effect(() => {
    const ids = engine.entries.map((entry) => entry.id);
    if (ids.includes(untrack(() => selected))) return;
    selected = ids[0] ?? "";
  });

  const options = { locale } as const;
  const noArgs = (
    message: (inputs?: undefined, options?: { locale?: UiLocale }) => string,
  ): string => message(undefined, options);
  const GROUP_HEADINGS = {
    [PaletteGroups.JumpTo.id]: noArgs(palette_group_jump_to),
    [PaletteGroups.RecentQueries.id]: noArgs(palette_group_recent_queries),
    [PaletteGroups.QuranText.id]: noArgs(palette_group_quran_text),
    [PaletteGroups.TranslationText.id]: noArgs(palette_group_translation_text),
    [PaletteGroups.Surahs.id]: noArgs(palette_group_surahs),
    [PaletteGroups.Ranges.id]: noArgs(palette_group_ranges),
    [PaletteGroups.Sajdas.id]: noArgs(palette_group_sajdas),
    [PaletteGroups.Site.id]: noArgs(palette_group_site),
    [PaletteGroups.Actions.id]: noArgs(palette_group_actions),
  } satisfies Record<string, string>;
  const headingFor = (group: PaletteGroup): string =>
    GROUP_HEADINGS[group.id as keyof typeof GROUP_HEADINGS] ?? group.label;

  const query = $derived(commandPalette.query.trim());
  const showEmpty = $derived(
    engine.ready && !engine.searching && query.length > 0 && engine.entries.length === 0,
  );

  const status = $derived.by(() => {
    if (engine.catalogueFailed) {
      return "The Quran catalogue could not be loaded. Check your connection and reopen search.";
    }
    if (!engine.ready) return "Loading the Quran catalogue…";
    if (engine.searching && engine.entries.length === 0) return "Searching the Quran text…";
    return "";
  });

  const isStacked = (entry: PaletteEntry): boolean =>
    entry.arabic !== undefined || entry.preview !== undefined;

  const ROW =
    "min-h-12 cursor-pointer gap-3 px-3 py-2 data-selected:bg-foreground/8 data-selected:**:[svg]:text-brand-ink";

  function activate(entry: PaletteEntry): void {
    entry.run?.();
    if (!entry.href && !entry.keepOpen) commandPalette.hide();
  }
</script>

<Dialog.Root bind:open={commandPalette.open}>
  <Dialog.Content
    showCloseButton={false}
    lang={locale}
    dir={direction}
    class="top-3 h-[min(32rem,62dvh)] max-w-[calc(100%-1.5rem)] translate-y-0 bg-transparent p-0 ring-0 sm:top-1/2 sm:h-[min(36rem,calc(100dvh-3rem))] sm:max-w-2xl sm:-translate-y-1/2"
  >
    <Dialog.Title class="sr-only">Global search</Dialog.Title>
    <Glass class="h-full [--frost-fill:90%] dark:[--frost-fill:80%] min-h-0 overflow-hidden rounded-overlay">
      <Cmd.Root
        bind:value={selected}
        shouldFilter={false}
        label="Global search"
        loop
        class="bg-transparent p-0"
      >
        <PaletteInput
          bind:ref={inputEl}
          bind:value={() => commandPalette.query, (v) => commandPalette.setQuery(v)}
          searching={engine.searching}
          {listId}
        />

        <Cmd.List id={listId} class="max-h-none min-h-0 flex-1 scroll-py-2 py-1">
          {#if status}
            <Cmd.Loading class="px-6 py-12 text-center text-sm text-muted-foreground">
              {status}
            </Cmd.Loading>
          {/if}

          {#if showEmpty}
            <Cmd.Empty forceMount class="px-6 py-12 text-muted-foreground">
              No matches for “{query}”.
              {#if engine.failedSources.length > 0}
                Some sources are unavailable right now.
              {/if}
            </Cmd.Empty>
          {/if}

          {#each engine.sections as section (section.group.id)}
            <Cmd.Group
              heading={headingFor(section.group)}
              value={section.group.id}
              class="px-1 py-1 sm:px-3 **:data-command-group-heading:px-3"
            >
              {#each section.entries as entry (entry.id)}
                {#snippet body()}
                  <span
                    class="flex size-9 flex-none items-center justify-center rounded-control border border-border text-foreground-secondary transition-colors group-data-selected/command-item:border-primary/60"
                  >
                    <Icon name={entry.icon} size={18} />
                  </span>
                  <span class="flex min-w-0 flex-col gap-1">
                    <span class="truncate text-base text-foreground"><bdi>{entry.label}</bdi></span>
                    {#if entry.preview?.dir}
                      <HighlightedText
                        text={entry.preview.text}
                        highlights={entry.preview.highlights}
                        dir={entry.preview.dir}
                        class="line-clamp-2 text-sm"
                      />
                    {:else if entry.preview}
                      <HighlightedArabic
                        text={entry.preview.text}
                        highlights={entry.preview.highlights}
                        class="line-clamp-2 text-xl"
                      />
                    {:else if entry.arabic && entry.detail}
                      <span class="truncate text-xs text-muted-foreground">{entry.detail}</span>
                    {/if}
                  </span>
                  {#if entry.arabic}
                    <span class="ms-auto flex-none sm:ps-4">
                      <span
                        lang="ar"
                        dir="rtl"
                        class="text-lg sm:text-xl"
                        style="font-family:var(--font-arabic);line-height:1.8"
                      >
                        {entry.arabic}
                      </span>
                    </span>
                  {/if}
                  {#if entry.detail && !isStacked(entry)}
                    <Cmd.Shortcut class="min-w-0 flex-1 truncate ps-4 text-end">{entry.detail}</Cmd.Shortcut>
                  {/if}
                {/snippet}

                {#if entry.href}
                  <Cmd.LinkItem
                    value={entry.id}
                    href={resolveHref(entry.href)}
                    onSelect={() => activate(entry)}
                    class={ROW}
                  >
                    {@render body()}
                  </Cmd.LinkItem>
                {:else}
                  <Cmd.Item value={entry.id} onSelect={() => activate(entry)} class={ROW}>
                    {@render body()}
                  </Cmd.Item>
                {/if}
              {/each}
            </Cmd.Group>
          {/each}
        </Cmd.List>

        <div
          class="flex h-11 flex-none items-center justify-between gap-3 border-t border-border px-4 sm:px-6 text-xs text-muted-foreground"
        >
          <span class="truncate">
            {noArgs(palette_try)}
            <bdi dir="ltr">
              <code class="text-foreground">2:255</code>, <code class="text-foreground">juz 5</code>,
              <code class="text-foreground">page 100</code>
            </bdi>
          </span>
          <span class="hidden flex-none items-center gap-1 sm:flex" aria-hidden="true">
            <Kbd>↑</Kbd>
            <Kbd>↓</Kbd>
            <Kbd class="ms-1">↵</Kbd>
          </span>
        </div>
      </Cmd.Root>
    </Glass>
  </Dialog.Content>
</Dialog.Root>
