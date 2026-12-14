<script lang="ts">
  import { Notice, SettingRow, SettingsSection, Tag } from "@hmziqrs/brand-svelte";
  import { onMount } from "svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import { createLogoutFlow } from "#lib/auth/flows.svelte.js";
  import { installPurgeHook } from "#lib/auth/purge-hook.js";
  import { isMessagingConfigured } from "#lib/firebase/index.js";
  import { notificationsStatus } from "#lib/components/notifications/notifications-copy.js";
  import { consent } from "#lib/stores/consent.svelte.js";
  import { notifications } from "#lib/stores/notifications.svelte.js";
  import type { SettingsCopy } from "#lib/i18n/settings-copy.js";
  import GoalReminders from "./GoalReminders.svelte";
  import SettingSwitch from "./SettingSwitch.svelte";

  let {
    id,
    heading,
    copy,
  }: {
    id: string;
    heading: string;
    copy: SettingsCopy["privacy"];
  } = $props();

  const logout = createLogoutFlow();
  const signedIn = $derived(authState.status === "authenticated");

  onMount(() => {
    installPurgeHook(authState);
  });

  function toggleAnalytics(): void {
    consent.setAnalytics(!consent.analytics);
  }

  async function onSignOut(): Promise<void> {
    if (logout.pending) return;
    await logout.run();
  }

  const notificationsLabel = $derived(
    notificationsStatus(copy.notificationsStatus)({
      configured: isMessagingConfigured,
      supported: notifications.supported,
      permission: notifications.permission,
      subscribed: notifications.subscribed,
      pushError: notifications.pushError,
    }),
  );
</script>

<div {id} tabindex="-1" class="scroll-mt-24 outline-none">
  <SettingsSection title={heading} description={copy.intro}>
    <SettingRow label={copy.analytics} for="privacy-analytics" orientation="horizontal">
      <SettingSwitch
        id="privacy-analytics"
        checked={consent.analytics}
        onToggle={toggleAnalytics}
      />
    </SettingRow>

    <SettingRow label={copy.notifications} orientation="horizontal">
      <Tag tone={notifications.subscribed ? "success" : undefined}>{notificationsLabel}</Tag>
    </SettingRow>

    <GoalReminders copy={copy.reminders} />

    {#if signedIn}
      <SettingRow label={copy.signOut} orientation="horizontal">
        <div class="flex flex-wrap items-center gap-3">
          {#if logout.genericError}
            <Notice tone="destructive" title={copy.signOutError} role="alert" aria-live="assertive" />
          {/if}
          <Button
            variant="outline-ink"
            size="sm"
            disabled={logout.pending}
            onclick={onSignOut}
          >
            {copy.signOut}
          </Button>
        </div>
      </SettingRow>
    {/if}

    {#snippet footer()}
      <p class="border-t border-border px-4 py-4 text-sm text-muted-foreground sm:px-6">
        {copy.syncNote}
      </p>
    {/snippet}
  </SettingsSection>
</div>
