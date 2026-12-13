<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { page } from "$app/state";
  import { SidebarProvider, SidebarInset, SidebarTrigger } from "#lib/components/ui/sidebar/index.js";
  import { Container } from "#lib/components/index.js";
  import { getReaderUiCopy } from "#lib/i18n/reader-copy.js";
  import { translationIdFromSegments } from "#lib/data/quran.js";
  import { reader } from "#lib/stores/reader.svelte.js";
  import { indopakFont } from "#lib/quran/view/indopak-font.svelte.js";
  import { stickyNav } from "#lib/stores/sticky-nav.svelte.js";
  import AppSidebar from "./Sidebar.svelte";
  import { changeTypography } from "./typography-change";
  import PositionIndicator from "./PositionIndicator.svelte";
  import TranslationButton from "./TranslationButton.svelte";
  import ReaderModeToggle from "./ReaderModeToggle.svelte";
  import PinsDrawer from "./PinsDrawer.svelte";

  let {
    header,
    position = null,
    textTools = true,
    translationsTool = false,
    onStackChanged = null,
    children,
  }: {
    header: Snippet;
    position?: { globalPage: number; juz?: number | null; hizb?: number | null } | null;
    textTools?: boolean;
    translationsTool?: boolean;
    onStackChanged?: (() => void) | null;
    children: Snippet;
  } = $props();
  let mounted = $state(false);
  const copy = getReaderUiCopy();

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
</script>

<section lang={copy.locale} dir={copy.direction} data-reader-shell>
<SidebarProvider open={false}>
  {#if mounted}
    <AppSidebar />
  {/if}

  <SidebarInset>
    <header
      style:top={headerTop}
      class="sticky z-30 border-b border-border bg-transparent transition-[top] duration-200 ease-out"
    >
      <div class="mx-auto flex h-14 w-full max-w-[82rem] items-center gap-2 px-6 sm:gap-3">
        {#if mounted}
          <SidebarTrigger aria-label={copy.nav.sidebarToggle} title={copy.nav.sidebarToggle} />
          {#if textTools || translationsTool}
            <TranslationButton {routeTranslationId} {onStackChanged} />
          {/if}
          {#if textTools}
            <PinsDrawer />
          {/if}
        {/if}
        <div class="flex min-w-0 flex-1 items-center gap-3 overflow-hidden whitespace-nowrap">
          {@render header()}
          {#if position}
            <PositionIndicator initial={position} />
          {/if}
        </div>
        {#if mounted && textTools}
          <ReaderModeToggle />
          <div
            class="flex flex-none items-center gap-1 rounded-control border border-border p-1"
            role="group"
            aria-label={copy.shell.arabicTextSizeLabel}
          >
            <button
              type="button"
              onclick={() => changeTypography(() => reader.smaller())}
              aria-label={copy.shell.smallerArabicTextLabel}
              class="flex h-8 w-8 items-center justify-center rounded-button text-xs font-medium text-foreground-secondary transition-colors hover:bg-surface-hover hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring active:translate-y-px sm:w-9"
            >
              A&minus;
            </button>
            <span class="h-4 w-px bg-border" aria-hidden="true"></span>
            <button
              type="button"
              onclick={() => changeTypography(() => reader.bigger())}
              aria-label={copy.shell.largerArabicTextLabel}
              class="flex h-8 w-8 items-center justify-center rounded-button text-sm font-medium text-foreground-secondary transition-colors hover:bg-surface-hover hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring active:translate-y-px sm:w-9"
            >
              A+
            </button>
          </div>
        {/if}
      </div>
    </header>

    <Container class="py-6">
      {#if mounted && reader.arabicScript === "indopak" && indopakFont.status === "loading"}
        <p role="status" class="mb-4 text-sm text-foreground-secondary">{copy.shell.indopakFontLoading}</p>
      {:else if mounted && reader.arabicScript === "indopak" && indopakFont.status === "error"}
        <div role="alert" class="mb-4 flex flex-wrap items-center gap-3 rounded-card border border-border bg-surface p-4 text-sm">
          <p>{copy.shell.indopakFontUnavailable}</p>
          <button type="button" onclick={() => window.location.reload()} class="rounded-pill border border-border bg-background px-3 py-2 text-xs font-medium transition-colors hover:border-border-strong hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring">{copy.shell.reloadPage}</button>
        </div>
      {/if}
      {@render children()}
    </Container>
  </SidebarInset>
</SidebarProvider>
</section>
