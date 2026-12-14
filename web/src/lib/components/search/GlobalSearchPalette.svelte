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
    palette_group_app_pages,
    palette_group_jump_to,
    palette_group_quran_text,
    palette_group_ranges,
    palette_group_recent_queries,
    palette_group_sajdas,
    palette_group_settings,
    palette_group_site,
    palette_group_surahs,
    palette_group_translation_text,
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
  import * as Cmd from "#lib/components/ui/command/index.js";
  import { Icon } from "#lib/components/icon/index.js";
  import { HighlightedArabic } from "#lib/components/text/index.js";
  import HighlightedText from "#lib/components/text/HighlightedText.svelte";
  import VoiceSearchButton from "#lib/components/search/VoiceSearchButton.svelte";

  registerBuiltinPaletteSources();

  // SAFETY: paraglide is compiled for exactly the UI locales (en/ar in messages/), so getLocale() only ever returns a UiLocale at runtime.
  const locale = getLocale() as UiLocale;
  const direction = uiDirection(locale);
  const routeContext = $derived<SurahRouteContext>(routeContextFromParams(page.params));

  const engine = createPaletteEngine({
    query: () => commandPalette.query,
    open: () => commandPalette.open,
    routeContext: () => routeContext,
  });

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
      if (target instanceof Node && el.closest("[data-slot=command-dialog]")?.contains(target)) {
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
    [PaletteGroups.Settings.id]: noArgs(palette_group_settings),
    [PaletteGroups.AppPages.id]: noArgs(palette_group_app_pages),
    [PaletteGroups.Site.id]: noArgs(palette_group_site),
    [PaletteGroups.Actions.id]: noArgs(palette_group_actions),
  } satisfies Record<string, string>;
  // SAFETY: PaletteGroup.id comes from the PaletteGroups registry; unknown ids fall back to group.label.
  const headingFor = (group: PaletteGroup): string =>
    GROUP_HEADINGS[group.id as keyof typeof GROUP_HEADINGS] ?? group.label;

  const query = $derived(commandPalette.query.trim());
  const showEmpty = $derived(
    engine.ready && !engine.searching && query.length > 0 && engine.entries.length === 0,
  );

  function activate(entry: PaletteEntry): void {
    entry.run?.();
    if (!entry.href && !entry.keepOpen) commandPalette.hide();
  }
</script>

<Cmd.Dialog
  bind:open={commandPalette.open}
  bind:value={selected}
  shouldFilter={false}
  lang={locale}
  dir={direction}
  label="Global search"
  loop
>
  <Cmd.Input
    bind:ref={inputEl}
    bind:value={() => commandPalette.query, (v) => commandPalette.setQuery(v)}
    placeholder="Search verses, surahs, juz, pages…"
    aria-label="Search the Quran and the site"
  />

  <div class="border-b border-border px-4 py-2">
    <VoiceSearchButton onTranscript={(transcript) => commandPalette.setQuery(transcript)} />
  </div>

  <Cmd.List>
    {#if engine.catalogueFailed}
      <Cmd.Empty forceMount>
        The Quran catalogue could not be loaded. Check your connection and reopen search.
      </Cmd.Empty>
    {:else if !engine.ready}
      <Cmd.Loading>Loading the Quran catalogue…</Cmd.Loading>
    {:else if engine.searching}
      <Cmd.Loading>Searching the Quran text…</Cmd.Loading>
    {/if}

    {#if showEmpty}
      <Cmd.Empty forceMount>
        No matches for “{query}”.
        {#if engine.failedSources.length > 0}
          Some sources are unavailable right now.
        {/if}
      </Cmd.Empty>
    {/if}

    {#each engine.sections as section (section.group.id)}
      <Cmd.Group heading={headingFor(section.group)} value={section.group.id}>
        {#each section.entries as entry (entry.id)}
          {#snippet body()}
            <span
              class="flex size-7 flex-none items-center justify-center rounded-sm border border-border text-foreground-secondary"
            >
              <Icon name={entry.icon} size={15} />
            </span>
            <span class="flex min-w-0 flex-col gap-1">
              <span class="truncate text-foreground">{entry.label}</span>
              {#if entry.preview?.dir}
                <HighlightedText
                  text={entry.preview.text}
                  highlights={entry.preview.highlights}
                  dir={entry.preview.dir}
                  class="line-clamp-2 text-xs leading-normal"
                />
              {:else if entry.preview}
                <HighlightedArabic
                  text={entry.preview.text}
                  highlights={entry.preview.highlights}
                  class="line-clamp-2 text-[19px] leading-[1.9]"
                />
              {:else if entry.detail}
                <span class="truncate text-xs text-foreground-secondary">{entry.detail}</span>
              {/if}
            </span>
            {#if entry.arabic}
              <span class="ms-auto flex-none">
                <span dir="rtl" class="font-arabic text-base leading-[1.9]">
                  {entry.arabic}
                </span>
              </span>
            {/if}
          {/snippet}

          {#if entry.href}
            <Cmd.LinkItem
              value={entry.id}
              href={resolveHref(entry.href)}
              onSelect={() => activate(entry)}
            >
              {@render body()}
            </Cmd.LinkItem>
          {:else}
            <Cmd.Item value={entry.id} onSelect={() => activate(entry)}>
              {@render body()}
            </Cmd.Item>
          {/if}
        {/each}
      </Cmd.Group>
    {/each}
  </Cmd.List>

  <div
    class="flex items-center justify-between gap-3 border-t border-border px-4 py-2 text-xs text-muted-foreground"
  >
    <span class="truncate">
      Try <code class="text-foreground-secondary">2:255</code>, <code class="text-foreground-secondary">juz 5</code>,
      <code class="text-foreground-secondary">page 100</code>
    </span>
    <span class="flex flex-none items-center gap-2">
      <Cmd.Shortcut>↵</Cmd.Shortcut>
      <Cmd.Shortcut>esc</Cmd.Shortcut>
    </span>
  </div>
</Cmd.Dialog>
