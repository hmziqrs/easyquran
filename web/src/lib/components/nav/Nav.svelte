<script lang="ts">
  import { onMount } from "svelte";
  import { fly, fade } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { page } from "$app/state";
  import { cn } from "#lib/utils.js";
  import { prefs } from "#lib/stores/prefs.svelte.js";
  import { online } from "#lib/offline/online.svelte.js";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import { authModal } from "#lib/auth/auth-modal.svelte.js";
  import { Icon } from "#lib/components/icon/index.js";
  import { Brand } from "#lib/components/brand/index.js";
  import { SearchTrigger } from "#lib/components/search/index.js";
  import { stickyNav } from "#lib/stores/sticky-nav.svelte.js";
  import type {
    BrandResolvedCopy,
    MarketingDirection,
    NavResolvedCopy,
  } from "#lib/i18n/marketing-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";

  const FOCUSABLE = 'a[href], button:not([disabled]), [tabindex]:not([tabindex="-1"])';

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
  }: {
    collapsible?: boolean;
    copy?: NavResolvedCopy;
    brandCopy?: BrandResolvedCopy;
    brandHomeHref?: `/${string}`;
    indexLinks?: readonly NavIndexLink[];
    direction?: MarketingDirection;
  } = $props();

  let open = $state(false);
  let atTop = $state(true);
  let toggleBtn: HTMLButtonElement | undefined = $state();
  let panelEl: HTMLDivElement | undefined = $state();

  let lastY = 0;
  let ticking = false;

  onMount(() => {
    authState.hydrate();
    atTop = window.scrollY <= 8;
  });

  function trackDirection(y: number): void {
    if (!collapsible || stickyNav.scrollSuppressed || open) return;
    if (y <= 8 || y < lastY - 5) stickyNav.expand();
    else if (y > lastY + 5) stickyNav.collapse();
  }

  function onScroll() {
    if (ticking) return;
    ticking = true;
    requestAnimationFrame(() => {
      const y = window.scrollY;
      atTop = y <= 8;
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

  let wasOpen = false;
  $effect(() => {
    const isOpen = open;
    if (isOpen) {
      const first = panelEl?.querySelector<HTMLElement>(FOCUSABLE);
      first?.focus();
    } else if (wasOpen) {
      toggleBtn?.focus();
    }
    wasOpen = isOpen;
  });

  function isCurrent(href: string): boolean {
    const path = page.url.pathname.replace(/\/+$/, "");
    return path === href || path.startsWith(`${href}/`);
  }

  let accountHref: "/account" | "/login" = $derived(
    authState.authenticated ? "/account" : "/login",
  );
  let accountLabel = $derived(authState.authenticated ? copy.account : copy.signIn);
  let panelOffset = $derived(direction === "rtl" ? -320 : 320);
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
  function onKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") open = false;
  }
  function onPanelKeydown(e: KeyboardEvent) {
    if (e.key !== "Tab" || !panelEl) return;
    const focusables = Array.from(panelEl.querySelectorAll<HTMLElement>(FOCUSABLE));
    const first = focusables.at(0);
    const last = focusables.at(-1);
    if (!first || !last) return;
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first.focus();
    }
  }

  const iconButton =
    "inline-flex size-10 items-center justify-center rounded-button text-muted-foreground transition-colors hover:bg-surface-hover hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring";
  const panelRow =
    "flex w-full items-center gap-3 rounded-control px-3 py-3 text-body text-foreground-secondary transition-colors hover:bg-surface-hover hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring";
</script>

<svelte:window onkeydown={onKeydown} onscroll={onScroll} />

<nav
  aria-label={copy.primaryLabel}
  style:top={navTop}
  class={cn(
    "sticky z-50 transition-[top,background-color] duration-200 ease-out",
    atTop && !open ? "bg-transparent" : "bg-background",
  )}
>
  <div class="mx-auto flex h-14 w-full max-w-[1200px] items-center gap-8 px-6">
    <span class="flex-none" inert={open || undefined} aria-hidden={open || undefined}>
      <Brand homeHref={brandHomeHref} homeLabel={brandCopy.homeLabel} />
    </span>

    {#if indexLinks.length > 0}
      <ul class="hidden items-center gap-6 lg:flex" inert={open || undefined}>
        {#each indexLinks as link (link.href)}
          <li>
            <a
              href={link.href}
              data-sveltekit-preload-data="hover"
              aria-current={isCurrent(link.href) ? "page" : undefined}
              class="text-body text-muted-foreground transition-colors hover:text-foreground aria-[current=page]:text-foreground"
            >{link.label}</a>
          </li>
        {/each}
      </ul>
    {/if}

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
      <a
        href={publicHref(accountHref)}
        aria-label={accountLabel}
        title={accountLabel}
        inert={open || undefined}
        aria-hidden={open || undefined}
        onclick={onAccountClick}
        class={iconButton}
      >
        <Icon name="user" size={18} title={accountLabel} />
      </a>
      <button
        type="button"
        onclick={toggle}
        aria-expanded={open}
        aria-controls="site-panel"
        aria-label={open ? copy.closePanel : copy.openPanel}
        title={open ? copy.closePanel : copy.openPanel}
        bind:this={toggleBtn}
        class={iconButton}
      >
        <Icon name={open ? "x" : "menu"} size={20} />
      </button>
    </div>
  </div>
</nav>

{#if open}
  <button
    type="button"
    aria-label={copy.closePanel}
    tabindex="-1"
    class="fixed inset-0 top-14 z-40 cursor-default bg-foreground/10"
    transition:fade={{ duration: 150 }}
    onclick={close}
  ></button>
  <div
    id="site-panel"
    role="dialog"
    aria-modal="true"
    aria-label={copy.sitePanel}
    dir={direction}
    tabindex="-1"
    bind:this={panelEl}
    onkeydown={onPanelKeydown}
    transition:fly={{ x: panelOffset, duration: 200, easing: cubicOut }}
    class="fixed end-0 top-14 bottom-0 z-50 flex w-[320px] max-w-[88vw] flex-col gap-6 overflow-y-auto border-s border-border bg-background p-4"
  >
    {#if indexLinks.length > 0}
      <ul class="flex flex-col lg:hidden">
        {#each indexLinks as link (link.href)}
          <li>
            <a
              href={link.href}
              aria-current={isCurrent(link.href) ? "page" : undefined}
              class={cn(panelRow, "aria-[current=page]:text-foreground")}
            >{link.label}</a>
          </li>
        {/each}
      </ul>
    {/if}

    <ul class="flex flex-col">
      {#each panelLinks as link (link.href)}
        <li>
          <a href={link.href} class={panelRow}>
            <Icon name={link.icon} size={16} />
            {link.label}
          </a>
        </li>
      {/each}
      <li>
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
      </li>
    </ul>

    {#if offline}
      <p class="flex items-center gap-2 px-3 text-sm text-muted-foreground" role="status">
        <span class="inline-block size-2 rounded-pill bg-warning" aria-hidden="true"></span>
        {copy.offlineDetail}
      </p>
    {/if}
  </div>
{/if}
