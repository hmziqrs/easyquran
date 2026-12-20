<script lang="ts">
  import SettingRow from "@hmziqrs/brand-svelte/blocks/app/settings/setting-row.svelte";
  import SettingsSection from "@hmziqrs/brand-svelte/blocks/app/settings/settings-section.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { authModal } from "#lib/auth/auth-modal.svelte.js";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import type { SettingsCopy } from "#lib/i18n/settings-copy.js";

  let {
    id,
    heading,
    copy,
  }: {
    id: string;
    heading: string;
    copy: SettingsCopy["account"];
  } = $props();

  const signedIn = $derived(authState.status === "authenticated");
  const user = $derived(authState.user);
  const accountHref = $derived(publicHref("/account"));

  function signedInDetails(): string | undefined {
    const parts: string[] = [];
    if (user?.name) parts.push(copy.signedInAs(user.name));
    if (user?.email) parts.push(user.email);
    if (parts.length === 0) return undefined;
    return parts.join(" · ");
  }
</script>

<div {id} tabindex="-1" class="scroll-mt-24 outline-none">
  <SettingsSection title={heading} description={copy.intro}>
    {#if signedIn}
      <SettingRow
        label={copy.signedInHeading}
        description={signedInDetails()}
        orientation="horizontal"
      >
        <Button variant="outline-ink" size="sm" href={accountHref}>
          {copy.open}
        </Button>
      </SettingRow>
    {:else}
      <SettingRow
        label={copy.signIn}
        description={copy.signedOutNote}
        orientation="horizontal"
      >
        <Button variant="primary" size="sm" onclick={() => authModal.show("login")}>
          {copy.signIn}
        </Button>
      </SettingRow>
    {/if}

    {#snippet footer()}
      <p class="text-sm text-muted-foreground">
        {copy.deviceNote}
      </p>
    {/snippet}
  </SettingsSection>
</div>
