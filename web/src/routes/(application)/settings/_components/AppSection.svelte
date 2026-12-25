<script lang="ts">
  import SettingRow from "@hmziqrs/brand-svelte/blocks/app/settings/setting-row.svelte";
  import SettingsSection from "@hmziqrs/brand-svelte/blocks/app/settings/settings-section.svelte";
  import Tag from "@hmziqrs/brand-svelte/components/tag.svelte";
  import { Button } from "@hmziqrs/brand-svelte/ui/button";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { update } from "#lib/offline/update.svelte.js";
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

  function installDescription(): string | undefined {
    if (standalone) return copy.installStandaloneNote;
    if (installEvent) return undefined;
    return copy.installBrowserNote;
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

<div {id} tabindex="-1" class="scroll-mt-24 outline-none">
  <SettingsSection title={heading} description={copy.intro}>
    <SettingRow
      label={copy.installed}
      description={update.installedVersion === null ? copy.versionNotControlling : undefined}
      orientation="horizontal"
    >
      <span class="text-sm tabular-nums text-muted-foreground">{installedDisplay()}</span>
    </SettingRow>

    <SettingRow label={copy.latest} orientation="horizontal">
      <div class="flex flex-wrap items-center gap-3">
        <span class="text-sm tabular-nums text-muted-foreground">{update.latestVersion}</span>
        <a class="text-sm text-primary underline underline-offset-4" href={publicHref("/changelog")}>{copy.whatsNew}</a>
      </div>
    </SettingRow>

    <SettingRow label={copy.checkUpdates} orientation="horizontal">
      <div class="flex flex-wrap items-center gap-3" role="status">
        <Tag tone={statusTone()} marker>{statusLabel()}</Tag>
        {#if update.available}
          <Button variant="primary" size="sm" onclick={onApplyUpdate}>
            {copy.reloadUpdate}
          </Button>
        {/if}
        <Button variant="outline" size="sm" disabled={update.checking} onclick={onCheckUpdates}>
          {copy.checkUpdates}
        </Button>
      </div>
    </SettingRow>

    <SettingRow
      label={copy.install}
      description={installDescription()}
      orientation="horizontal"
    >
      {#if !standalone && installEvent}
        <Button variant="primary" size="sm" onclick={onInstall}>
          {copy.install}
        </Button>
      {/if}
    </SettingRow>
  </SettingsSection>
</div>
