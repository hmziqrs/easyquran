<script lang="ts">
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { cn } from "#lib/utils.js";
  import { prefs } from "#lib/stores/prefs.svelte.js";
  import { online } from "#lib/offline/online.svelte.js";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import { authModal } from "#lib/auth/auth-modal.svelte.js";
  import { Icon, type IconName } from "#lib/components/icon/index.js";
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
    readonly icon?: IconName;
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

  function indexLinkIcon(link: NavIndexLink): IconName {
    if (link.icon) return link.icon;
    const segment = link.href.replace(/\/+$/, "").split("/").at(-1);
    if (segment === "juz") return "continuous";
    if (segment === "pages") return "page";
    if (segment === "yours") return "bookmark";
    return "book";
  }

  let accountHref: "/account" | "/login" = $derived(
    authState.authenticated ? "/account" : "/login",
  );
  let accountLabel = $derived(authState.authenticated ? copy.account : copy.signIn);
  let offline = $derived(online.hydrated && !online.online);

  const panelLinks = $derived([
    { href: publicHref("/search"), icon: "search", label: copy.searchPage },
    { href: publicHref("/bookmarks"), icon: "bookmark", label: copy.bookmarks },
    { href: publicHref("/settings"), icon: "rows", label: copy.settings },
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
                <Icon name="user" size={18} />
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
                <Icon name={open ? "x" : "menu"} size={20} />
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
          <li>
            <a
              href={link.href}
              aria-current={isCurrent(link.href) ? "page" : undefined}
              onclick={close}
              class={panelRow}
            >
              <Icon name={indexLinkIcon(link)} size={16} />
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
            <Icon name={link.icon} size={16} />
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
        <Icon name={prefs.theme === "dark" ? "moon" : "sun"} size={16} />
        {copy.appearance}
        <span class="ms-auto text-sm text-muted-foreground">{copy.themeNames[prefs.theme]}</span>
      </button>
    </div>
  </SheetContent>
</Sheet>
