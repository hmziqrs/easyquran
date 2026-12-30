<script lang="ts">
  import { tick } from "svelte";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import { browser } from "$app/env";
  import { AUDIO_ENABLED } from "#lib/audio/catalogue.js";
  import { getSettingsCopy } from "#lib/i18n/settings-copy.js";
  import type { IconName } from "#lib/components/icon/index.js";
  import AppearanceSection from "./_components/AppearanceSection.svelte";
  import StorageSection from "./_components/StorageSection.svelte";
  import ReadingSection from "./_components/ReadingSection.svelte";
  import AudioSection from "./_components/AudioSection.svelte";
  import AppSection from "./_components/AppSection.svelte";
  import PrivacySection from "./_components/PrivacySection.svelte";
  import AccountSection from "./_components/AccountSection.svelte";
  import DataSection from "./_components/DataSection.svelte";
  import SettingsShell from "./_components/SettingsShell.svelte";

  const copy = getSettingsCopy();

  type SectionId =
    | "storage"
    | "appearance"
    | "reading"
    | "audio"
    | "app"
    | "privacy"
    | "account"
    | "data";

  const sections: { id: SectionId; label: string; icon: IconName }[] = [
    { id: "storage", label: copy.nav.storage, icon: "database" },
    { id: "appearance", label: copy.nav.appearance, icon: "swatches" },
    { id: "reading", label: copy.nav.reading, icon: "book" },
    ...(AUDIO_ENABLED
      ? [{ id: "audio" as const, label: copy.nav.audio, icon: "play" as const }]
      : []),
    { id: "app", label: copy.nav.app, icon: "arrows-clockwise" },
    { id: "privacy", label: copy.nav.privacy, icon: "shield" },
    { id: "data", label: copy.nav.data, icon: "share" },
    { id: "account", label: copy.nav.account, icon: "user" },
  ];

  function isSectionId(value: string): value is SectionId {
    return sections.some((section) => section.id === value);
  }

  function sectionFromHash(hash: string): SectionId {
    const id = hash.slice(1);
    if (isSectionId(id)) return id;
    return "storage";
  }

  let active = $state<SectionId>(browser ? sectionFromHash(location.hash) : "storage");

  $effect(() => {
    active = sectionFromHash(location.hash);
    const syncFromHash = () => {
      active = sectionFromHash(location.hash);
    };
    window.addEventListener("hashchange", syncFromHash);
    return () => window.removeEventListener("hashchange", syncFromHash);
  });

  function select(id: string): void {
    if (!isSectionId(id) || active === id) return;
    active = id;
    void goto(`#${id}`, { state: page.state, shallow: true, replace: true });
    void tick().then(() => {
      document.getElementById(id)?.focus();
    });
  }
</script>

<svelte:head>
  <title>{copy.title} · EasyQuran</title>
  <meta name="robots" content="noindex, follow" />
</svelte:head>

<div lang={copy.locale} dir={copy.direction}>
  <SettingsShell {copy} {sections} {active} onSelect={select}>
    {#if active === "storage"}
      <StorageSection id="storage" heading={copy.nav.storage} copy={copy.storage} />
    {:else if active === "appearance"}
      <AppearanceSection
        id="appearance"
        heading={copy.nav.appearance}
        copy={copy.appearance}
        locale={copy.locale}
      />
    {:else if active === "reading"}
      <ReadingSection id="reading" heading={copy.nav.reading} copy={copy.reading} />
    {:else if active === "audio" && AUDIO_ENABLED}
      <AudioSection id="audio" heading={copy.nav.audio} />
    {:else if active === "app"}
      <AppSection id="app" heading={copy.nav.app} copy={copy.app} />
    {:else if active === "privacy"}
      <PrivacySection id="privacy" heading={copy.nav.privacy} copy={copy.privacy} />
    {:else if active === "data"}
      <DataSection id="data" heading={copy.nav.data} copy={copy.data} />
    {:else}
      <AccountSection id="account" heading={copy.nav.account} copy={copy.account} />
    {/if}
  </SettingsShell>
</div>
