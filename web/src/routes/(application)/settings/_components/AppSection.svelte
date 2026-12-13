<script lang="ts">
  import { SectionHead, Tag } from "@hmziqrs/brand-svelte";
  import { update } from "#lib/offline/update.svelte.js";
  import { cn } from "#lib/utils.js";
  import type { SettingsCopy } from "#lib/i18n/settings-copy.js";

  let {
    id,
    heading,
    copy,
  }: {
    id: string;
    heading: string;
    copy: SettingsCopy["app"];
  } = $props();

  interface InstallPromptEvent extends Event {
    prompt(): Promise<void>;
    userChoice: Promise<{ outcome: "accepted" | "dismissed" }>;
  }

  let standalone = $state(false);
  let installEvent = $state.raw<InstallPromptEvent | null>(null);

  const toggle = "rounded-pill border px-4 py-2 text-sm font-medium transition-colors duration-150";
  const on = "border-primary bg-primary-soft text-foreground";
  const off =
    "border-border text-foreground-secondary hover:border-border-strong hover:text-foreground";

  $effect(() => {
    const query = window.matchMedia("(display-mode: standalone)");
    standalone = query.matches;
    const onChange = (event: MediaQueryListEvent): void => {
      standalone = event.matches;
    };
    query.addEventListener("change", onChange);
    return () => query.removeEventListener("change", onChange);
  });

  $effect(() => {
    const onInstallPrompt = (event: Event): void => {
      event.preventDefault();
      // SAFETY: the beforeinstallprompt event's only consumed surface is prompt()/userChoice.
      installEvent = event as InstallPromptEvent;
    };
    window.addEventListener("beforeinstallprompt", onInstallPrompt);
    return () => window.removeEventListener("beforeinstallprompt", onInstallPrompt);
  });

  function statusLabel(): string {
    if (update.checking) return copy.statusChecking;
    if (update.available) return copy.statusUpdateReady;
    if (update.installedVersion !== null && update.installedVersion === update.latestVersion) {
      return copy.statusUpToDate;
    }
    return copy.statusUnknown;
  }

  function statusTone(): "brand" | "success" | undefined {
    if (update.available) return "brand";
    if (update.installedVersion !== null && update.installedVersion === update.latestVersion) {
      return "success";
    }
    return undefined;
  }

  function installedDisplay(): string {
    if (update.installedVersion !== null) return update.installedVersion;
    return update.latestVersion;
  }

  function onApplyUpdate(): void {
    update.apply();
  }

  async function onCheckUpdates(): Promise<void> {
    await update.checkNow();
  }

  async function onInstall(): Promise<void> {
    const event = installEvent;
    if (!event) return;
    try {
      await event.prompt();
    } finally {
      installEvent = null;
    }
  }
</script>

<div {id} tabindex="-1" class="flex max-w-[46rem] scroll-mt-24 flex-col gap-6">
  <SectionHead title={heading} lede={copy.intro} size="md" layout="stack" />

  <div class="divide-y divide-border overflow-hidden rounded-card border border-border bg-surface">
    <div class="flex flex-wrap items-center justify-between gap-4 px-4 py-4 sm:px-6">
      <span class="text-sm font-medium text-foreground">{copy.installed}</span>
      <div class="min-w-0 text-end">
        <span class="text-sm tabular-nums text-muted-foreground">{installedDisplay()}</span>
        {#if update.installedVersion === null}
          <p class="mt-1 text-xs text-muted-foreground">{copy.versionNotControlling}</p>
        {/if}
      </div>
    </div>

    <div class="flex flex-wrap items-center justify-between gap-4 px-4 py-4 sm:px-6">
      <span class="text-sm font-medium text-foreground">{copy.latest}</span>
      <span class="shrink-0 text-end text-sm tabular-nums text-muted-foreground">
        {update.latestVersion}
      </span>
    </div>

    <div class="flex flex-wrap items-center justify-between gap-4 px-4 py-4 sm:px-6" role="status">
      <Tag tone={statusTone()} marker>{statusLabel()}</Tag>
      {#if update.available}
        <button type="button" onclick={onApplyUpdate} class={cn(toggle, "shrink-0", on)}>
          {copy.reloadUpdate}
        </button>
      {/if}
    </div>

    <div class="flex flex-wrap items-center justify-between gap-4 px-4 py-4 sm:px-6">
      <span class="text-sm font-medium text-foreground">{copy.checkUpdates}</span>
      <button
        type="button"
        disabled={update.checking}
        onclick={onCheckUpdates}
        class={cn(
          toggle,
          "shrink-0",
          update.checking ? on : off,
          update.checking && "cursor-not-allowed opacity-50",
        )}
      >
        {copy.checkUpdates}
      </button>
    </div>

    <div class="flex flex-wrap items-center justify-between gap-4 px-4 py-4 sm:px-6">
      {#if standalone}
        <p class="min-w-0 text-sm text-muted-foreground">{copy.installStandaloneNote}</p>
      {:else if installEvent}
        <span class="text-sm font-medium text-foreground">{copy.install}</span>
        <button type="button" onclick={onInstall} class={cn(toggle, "shrink-0", on)}>
          {copy.install}
        </button>
      {:else}
        <p class="min-w-0 text-sm text-muted-foreground">{copy.installBrowserNote}</p>
      {/if}
    </div>
  </div>
</div>
