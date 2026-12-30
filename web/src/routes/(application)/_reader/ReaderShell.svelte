<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { mergeProps } from "bits-ui";
  import SlidersHorizontalIcon from "@lucide/svelte/icons/sliders-horizontal";
  import { page } from "$app/state";
  import { SidebarProvider, SidebarTrigger } from "@hmziqrs/brand-svelte/ui/sidebar";
  import { Popover, PopoverContent, PopoverTrigger } from "@hmziqrs/brand-svelte/ui/popover";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "@hmziqrs/brand-svelte/ui/tooltip";
  import { Container } from "#lib/components/index.js";
  import { Icon } from "#lib/components/icon/index.js";
  import { appLocale } from "#lib/i18n/app-locale.js";
  import { reader_pins_title } from "#lib/i18n/m/reader.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { translationIdFromSegments } from "#lib/data/quran.js";
  import { pins } from "#lib/stores/pins.svelte.js";
  import { reader } from "#lib/stores/reader.svelte.js";
  import { indopakFont } from "#lib/quran/view/indopak-font.svelte.js";
  import { stickyNav } from "#lib/stores/sticky-nav.svelte.js";
  import AppSidebar from "./Sidebar.svelte";
  import { changeTypography } from "./typography-change";
  import TranslationButton from "./TranslationButton.svelte";
  import ReaderModeToggle from "./ReaderModeToggle.svelte";
  import PinsDrawer from "./PinsDrawer.svelte";

  let {
    header,
    textTools = true,
    translationsTool = false,
    onStackChanged = null,
    children,
  }: {
    header: Snippet;
    textTools?: boolean;
    translationsTool?: boolean;
    onStackChanged?: (() => void) | null;
    children: Snippet;
  } = $props();
  let mounted = $state(false);
  let optionsOpen = $state(false);
  let pinsOpen = $state(false);
  const copy = getReaderUiCopy();
  const locale = { locale: appLocale() };

  let headerTop = $derived(stickyNav.collapsed ? "0px" : `${stickyNav.height}px`);

  const routeTranslationId = $derived(
    page.params.lang && page.params.translator
      ? translationIdFromSegments(page.params.lang, page.params.translator)
      : null,
  );

  onMount(() => {
    mounted = true;
    stickyNav.hasSubHeader = true;
    return () => {
      stickyNav.hasSubHeader = false;
    };
  });

  $effect(() => {
    if (!optionsOpen) return;
    const startY = window.scrollY;
    function onScroll(): void {
      if (Math.abs(window.scrollY - startY) > 4) {
        optionsOpen = false;
      }
    }
    window.addEventListener("scroll", onScroll, { passive: true });
    return () => window.removeEventListener("scroll", onScroll);
  });
</script>

<section lang={copy.locale} dir={copy.direction} data-reader-shell>
<SidebarProvider open={false}>
  {#if mounted}
    <AppSidebar />
  {/if}

  <div class="relative flex w-full flex-1 flex-col bg-background">
    <div class="h-(--nav-h)">
      <header
        style:top={headerTop}
        style:padding-right="var(--scrollbar-width, 0px)"
        class="fixed inset-x-0 z-50 transition-[top] duration-200 ease-out"
      >
        <TooltipProvider delayDuration={300}>
          <div class="mx-auto flex h-14 w-full max-w-[82rem] items-center gap-2 px-4 sm:gap-3 sm:px-6">
            {#if mounted}
              <Tooltip>
                <TooltipTrigger>
                  {#snippet child({ props })}
                    <SidebarTrigger {...props} size="icon-sm" aria-label={copy.nav.sidebarToggle} />
                  {/snippet}
                </TooltipTrigger>
                <TooltipContent>{copy.nav.sidebarToggle}</TooltipContent>
              </Tooltip>
            {/if}
            <div class="flex min-w-0 flex-1 items-center gap-3 overflow-hidden whitespace-nowrap">
              {@render header()}
            </div>
            {#if mounted && (textTools || translationsTool)}
              <TranslationButton {routeTranslationId} {onStackChanged} />
            {/if}
            {#if mounted && textTools}
              <div class="hidden md:flex">
                <ReaderModeToggle />
              </div>
              <Popover bind:open={optionsOpen}>
                <Tooltip>
                  <TooltipTrigger>
                    {#snippet child({ props: tooltipProps })}
                      <PopoverTrigger>
                        {#snippet child({ props: popoverProps })}
                          <button
                            type="button"
                            {...mergeProps(tooltipProps, popoverProps)}
                            aria-label={copy.appearanceTrigger}
                            data-reader-options-trigger
                            class="relative inline-flex size-9 shrink-0 touch-manipulation items-center justify-center rounded-control border border-border text-foreground-secondary transition-colors hover:border-border-strong hover:bg-brand/5 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring data-[state=open]:border-border-strong data-[state=open]:bg-brand/10 data-[state=open]:text-brand-ink"
                          >
                            <SlidersHorizontalIcon class="size-4" />
                            {#if pins.count > 0}
                              <span
                                aria-hidden="true"
                                class="absolute top-1 end-1 size-2 rounded-pill bg-brand"
                              ></span>
                            {/if}
                          </button>
                        {/snippet}
                      </PopoverTrigger>
                    {/snippet}
                  </TooltipTrigger>
                  <TooltipContent>{copy.appearanceTrigger}</TooltipContent>
                </Tooltip>
                <PopoverContent
                  align="end"
                  class="flex w-72 max-w-[calc(100vw-2rem)] flex-col gap-4 rounded-card border border-border bg-popover p-4 ring-0"
                >
                  <TooltipProvider delayDuration={300}>
                    <div class="flex flex-col gap-2 md:hidden">
                      <span class="text-xs font-medium text-muted-foreground">
                        {copy.shell.readingModeLabel}
                      </span>
                      <ReaderModeToggle fullWidth />
                    </div>

                    <div class="flex flex-col gap-2">
                      <div class="flex items-center justify-between gap-2">
                        <span class="text-xs font-medium text-muted-foreground">
                          {copy.shell.arabicTextSizeLabel}
                        </span>
                        <span class="text-xs tabular-nums text-muted-foreground">
                          {reader.arabicSizePx}
                        </span>
                      </div>
                      <div
                        class="grid h-9 grid-cols-2 items-center gap-1 rounded-control border border-border p-1"
                        role="group"
                        aria-label={copy.shell.arabicTextSizeLabel}
                      >
                        <Tooltip>
                          <TooltipTrigger>
                            {#snippet child({ props })}
                              <button
                                type="button"
                                {...props}
                                onclick={() => changeTypography(() => reader.smaller())}
                                aria-label={copy.shell.smallerArabicTextLabel}
                                class="flex h-full items-center justify-center rounded-control-inner text-xs font-medium text-foreground-secondary transition-colors hover:bg-brand/5 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
                              >
                                A&minus;
                              </button>
                            {/snippet}
                          </TooltipTrigger>
                          <TooltipContent side="bottom">{copy.shell.smallerArabicTextLabel}</TooltipContent>
                        </Tooltip>
                        <Tooltip>
                          <TooltipTrigger>
                            {#snippet child({ props })}
                              <button
                                type="button"
                                {...props}
                                onclick={() => changeTypography(() => reader.bigger())}
                                aria-label={copy.shell.largerArabicTextLabel}
                                class="flex h-full items-center justify-center rounded-control-inner text-sm font-medium text-foreground-secondary transition-colors hover:bg-brand/5 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
                              >
                                A+
                              </button>
                            {/snippet}
                          </TooltipTrigger>
                          <TooltipContent side="bottom">{copy.shell.largerArabicTextLabel}</TooltipContent>
                        </Tooltip>
                      </div>
                    </div>

                    {#if pins.count > 0}
                      <div class="border-t border-border pt-3">
                        <button
                          type="button"
                          data-pins-trigger
                          onclick={() => {
                            optionsOpen = false;
                            pinsOpen = true;
                          }}
                          class="flex w-full items-center justify-between gap-3 rounded-control border border-border px-3 py-2 text-sm font-medium text-foreground transition-colors hover:border-border-strong hover:bg-brand/5 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
                        >
                          <span class="flex items-center gap-2">
                            <Icon name="pin" size={15} class="text-muted-foreground" />
                            <span>{reader_pins_title(undefined, locale)}</span>
                          </span>
                          <span
                            class="flex h-6 min-w-6 items-center justify-center rounded-control bg-brand/10 px-2 text-xs font-medium text-brand-ink tabular-nums dark:bg-brand/20"
                          >
                            {pins.count}
                          </span>
                        </button>
                      </div>
                    {/if}
                  </TooltipProvider>
                </PopoverContent>
              </Popover>
              <PinsDrawer bind:open={pinsOpen} showTrigger={false} />
            {/if}
          </div>
        </TooltipProvider>
      </header>
    </div>

    <Container class="py-6">
      {#if mounted && reader.arabicScript === "indopak" && indopakFont.status === "loading"}
        <p role="status" class="mb-4 text-sm text-foreground-secondary">{copy.shell.indopakFontLoading}</p>
      {:else if mounted && reader.arabicScript === "indopak" && indopakFont.status === "error"}
        <div role="alert" class="mb-4 flex flex-wrap items-center gap-3 rounded-card border border-border p-4 text-sm">
          <p>{copy.shell.indopakFontUnavailable}</p>
          <button type="button" onclick={() => window.location.reload()} class="h-9 rounded-control border border-border px-3 text-xs font-medium transition-colors hover:border-border-strong hover:bg-brand/5 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring">{copy.shell.reloadPage}</button>
        </div>
      {/if}
      {@render children()}
    </Container>
  </div>
</SidebarProvider>
</section>
