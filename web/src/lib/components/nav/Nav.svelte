<script lang="ts">
  import { onMount, type Component } from "svelte";
  import Bookmark from "@lucide/svelte/icons/bookmark";
  import BookOpen from "@lucide/svelte/icons/book-open";
  import CircleUserRound from "@lucide/svelte/icons/circle-user-round";
  import FileText from "@lucide/svelte/icons/file-text";
  import Layers from "@lucide/svelte/icons/layers";
  import LibraryBig from "@lucide/svelte/icons/library-big";
  import Menu from "@lucide/svelte/icons/menu";
  import Moon from "@lucide/svelte/icons/moon";
  import Search from "@lucide/svelte/icons/search";
  import Settings from "@lucide/svelte/icons/settings";
  import Sun from "@lucide/svelte/icons/sun";
  import X from "@lucide/svelte/icons/x";
  import { page } from "$app/state";
  import { cn } from "#lib/utils.js";
  import { prefs } from "#lib/stores/prefs.svelte.js";
  import { online } from "#lib/offline/online.svelte.js";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import { authModal } from "#lib/auth/auth-modal.svelte.js";
  import { Brand } from "#lib/components/brand/index.js";
  import { SearchTrigger } from "#lib/components/search/index.js";
  import { Sheet, SheetContent, SheetTitle } from "@hmziqrs/brand-svelte/ui/sheet";
  import {
    Tooltip,
    TooltipContent,
    TooltipProvider,
    TooltipTrigger,
  } from "@hmziqrs/brand-svelte/ui/tooltip";
  import { stickyNav } from "#lib/stores/sticky-nav.svelte.js";
  import type {
    BrandResolvedCopy,
    MarketingDirection,
    NavResolvedCopy,
  } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";

  const DEFAULT_COPY: NavResolvedCopy = {
    primaryLabel: "Primary",
    offlineLabel: "Offline",
    offlineTitle: "You are offline",
    offlineDetail: "You are offline — cached content only.",
    searchQuran: "Search the Qur'an",
    searchPage: "Search",
    account: "Account",
    signIn: "Sign in",
    settings: "Settings",
    bookmarks: "Bookmarks",
    openPanel: "Open panel",
    closePanel: "Close panel",
    sitePanel: "Site panel",
    appearance: "Appearance",
    toggleTheme: "Toggle theme",
    theme: "Theme",
    themeNames: { dark: "Dark", light: "Light" },
  };

  const DEFAULT_BRAND_COPY: BrandResolvedCopy = { homeLabel: "EasyQuran · home" };

  interface NavIndexLink {
    readonly label: string;
    readonly href: string;
  }

  let {
    collapsible = false,
    copy = DEFAULT_COPY,
    brandCopy = DEFAULT_BRAND_COPY,
    brandHomeHref = "/",
    indexLinks = [],
    direction = "ltr",
    overHero = false,
  }: {
    collapsible?: boolean;
    copy?: NavResolvedCopy;
    brandCopy?: BrandResolvedCopy;
    brandHomeHref?: `/${string}`;
    indexLinks?: readonly NavIndexLink[];
    direction?: MarketingDirection;
    overHero?: boolean;
  } = $props();

  let open = $state(false);
  let pastWater = $state(false);
  const overWater = $derived(overHero && !pastWater);
  const waterTheme = $derived(
    overWater ? { "data-palette": "sacred", "data-mode": "dark" } : {},
  );

  function trackWater(): void {
    const water = document.querySelector("[data-water]");
    pastWater = !water || water.getBoundingClientRect().bottom <= stickyNav.height;
  }

  let lastY = 0;
  let ticking = false;

  onMount(() => {
    trackWater();
    authState.hydrate();
  });

  function trackDirection(y: number): void {
    if (!collapsible || stickyNav.scrollSuppressed || open) return;
    if (y <= 8 || y < lastY - 5) stickyNav.expand();
    else if (y > lastY + 5) stickyNav.collapse();
  }

  function onScroll() {
    trackWater();
    if (!collapsible || ticking) return;
    ticking = true;
    requestAnimationFrame(() => {
      const y = window.scrollY;
      trackDirection(y);
      lastY = y;
      ticking = false;
    });
  }

  $effect(() => {
    void page.url.pathname;
    open = false;
    stickyNav.expand();
    lastY = 0;
  });

  let hidden = $derived(collapsible && stickyNav.collapsed && !open);
  let navTop = $derived(hidden ? `-${stickyNav.height}px` : "0px");
  let backdropHeight = $derived(
    stickyNav.hasSubHeader && !hidden ? `${stickyNav.height * 2}px` : `${stickyNav.height}px`,
  );

  function isCurrent(href: string): boolean {
    const path = page.url.pathname.replace(/\/+$/, "");
    return path === href || path.startsWith(`${href}/`);
  }

  const INDEX_ICONS: Partial<Record<string, Component>> = {
    juz: Layers,
    pages: FileText,
    yours: LibraryBig,
  };

  function indexLinkIcon(link: NavIndexLink): Component {
    const segment = link.href.replace(/\/+$/, "").split("/").at(-1) ?? "";
    return INDEX_ICONS[segment] ?? BookOpen;
  }

  let accountHref: "/account" | "/login" = $derived(
    authState.authenticated ? "/account" : "/login",
  );
  let accountLabel = $derived(authState.authenticated ? copy.account : copy.signIn);
  let offline = $derived(online.hydrated && !online.online);

  const panelLinks = $derived([
    { href: publicHref("/search"), icon: Search, label: copy.searchPage },
    { href: publicHref("/bookmarks"), icon: Bookmark, label: copy.bookmarks },
    { href: publicHref("/settings"), icon: Settings, label: copy.settings },
  ] as const);

  function toggle() {
    open = !open;
  }
  function close() {
    open = false;
  }
  function onAccountClick(e: MouseEvent): void {
    if (authState.authenticated) return;
    if (e.defaultPrevented || e.button !== 0) return;
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    e.preventDefault();
    authModal.show("login");
  }

  const iconButton =
    "inline-flex size-9 items-center justify-center rounded-control text-muted-foreground transition-colors hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring dark:hover:bg-muted/50";
  const panelRow =
    "flex h-9 w-full items-center gap-3 rounded-control px-3 text-sm font-medium text-foreground-secondary transition-colors hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring aria-[current=page]:bg-brand/10 aria-[current=page]:text-brand-ink dark:hover:bg-muted/50 dark:aria-[current=page]:bg-brand/20";
</script>

<svelte:window onscroll={onScroll} />

<div
  {...waterTheme}
  aria-hidden="true"
  style:height={backdropHeight}
  class="pointer-events-none fixed inset-x-0 top-0 z-20 bg-background/40 backdrop-blur-sm backdrop-saturate-150 transition-[height] duration-200 ease-out"
></div>

<nav
  {...waterTheme}
  aria-label={copy.primaryLabel}
  style:top={navTop}
  class={cn(
    "sticky z-50 bg-transparent",
    collapsible && "transition-[top] duration-200 ease-out",
    overWater && "dark frost-ink",
  )}
>
  <div class="mx-auto flex h-14 w-full max-w-[82rem] items-center gap-4 px-6">
    <span class="flex-none" inert={open || undefined} aria-hidden={open || undefined}>
      <Brand homeHref={brandHomeHref} homeLabel={brandCopy.homeLabel} />
    </span>

    <div class="ms-auto flex items-center gap-1">
      {#if offline}
        <span
          class="me-2 inline-flex items-center gap-2 text-sm text-muted-foreground"
          role="status"
          title={copy.offlineTitle}
        >
          <span class="inline-block size-2 rounded-pill bg-warning" aria-hidden="true"></span>
          <span class="hidden sm:inline">{copy.offlineLabel}</span>
          <span class="sr-only sm:hidden">{copy.offlineLabel}</span>
        </span>
      {/if}
      <SearchTrigger label={copy.searchQuran} inert={open} />
      <TooltipProvider delayDuration={300}>
        <Tooltip>
          <TooltipTrigger>
            {#snippet child({ props })}
              <a
                {...props}
                href={publicHref(accountHref)}
                aria-label={accountLabel}
                inert={open || undefined}
                aria-hidden={open || undefined}
                onclick={onAccountClick}
                class={iconButton}
              >
                <CircleUserRound class="size-5" aria-hidden="true" />
              </a>
            {/snippet}
          </TooltipTrigger>
          <TooltipContent>{accountLabel}</TooltipContent>
        </Tooltip>
        <Tooltip>
          <TooltipTrigger>
            {#snippet child({ props })}
              <button
                {...props}
                type="button"
                onclick={toggle}
                aria-expanded={open}
                aria-controls="site-panel"
                aria-label={open ? copy.closePanel : copy.openPanel}
                class={iconButton}
              >
                {#if open}
                  <X class="size-5" aria-hidden="true" />
                {:else}
                  <Menu class="size-5" aria-hidden="true" />
                {/if}
              </button>
            {/snippet}
          </TooltipTrigger>
          <TooltipContent>{open ? copy.closePanel : copy.openPanel}</TooltipContent>
        </Tooltip>
      </TooltipProvider>
    </div>
  </div>
</nav>

<Sheet bind:open>
  <SheetContent
    id="site-panel"
    side="right"
    dir={direction}
    class="flex flex-col gap-4 bg-popover p-4"
  >
    <SheetTitle class="sr-only">{copy.sitePanel}</SheetTitle>
    <div class="flex h-9 items-center pe-12">
      <Brand homeHref={brandHomeHref} homeLabel={brandCopy.homeLabel} />
    </div>

    {#if indexLinks.length > 0}
      <ul class="flex flex-col gap-1 border-t border-border pt-4">
        {#each indexLinks as link (link.href)}
          {const LinkIcon = $derived(indexLinkIcon(link))}
          <li>
            <a
              href={link.href}
              aria-current={isCurrent(link.href) ? "page" : undefined}
              onclick={close}
              class={panelRow}
            >
              <LinkIcon class="size-4" aria-hidden="true" />
              {link.label}
            </a>
          </li>
        {/each}
      </ul>
    {/if}

    <ul class="flex flex-col gap-1 border-t border-border pt-4">
      {#each panelLinks as link (link.href)}
        <li>
          <a
            href={link.href}
            aria-current={isCurrent(link.href) ? "page" : undefined}
            onclick={close}
            class={panelRow}
          >
            <link.icon class="size-4" aria-hidden="true" />
            {link.label}
          </a>
        </li>
      {/each}
    </ul>

    {#if offline}
      <p class="flex items-center gap-2 px-3 text-sm text-muted-foreground" role="status">
        <span class="inline-block size-2 rounded-pill bg-warning" aria-hidden="true"></span>
        {copy.offlineDetail}
      </p>
    {/if}

    <div class="mt-auto border-t border-border pt-4">
      <button
        type="button"
        onclick={() => prefs.toggleTheme()}
        aria-label={copy.toggleTheme}
        class={panelRow}
      >
        {#if prefs.theme === "dark"}
          <Moon class="size-4" aria-hidden="true" />
        {:else}
          <Sun class="size-4" aria-hidden="true" />
        {/if}
        {copy.appearance}
        <span class="ms-auto text-sm text-muted-foreground">{copy.themeNames[prefs.theme]}</span>
      </button>
    </div>
  </SheetContent>
</Sheet>
