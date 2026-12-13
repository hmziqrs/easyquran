<script lang="ts">
  import { Notice, SectionHead, Tag } from "@hmziqrs/brand-svelte";
  import { onMount } from "svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import { createLogoutFlow } from "#lib/auth/flows.svelte.js";
  import { installPurgeHook } from "#lib/auth/purge-hook.js";
  import { isMessagingConfigured } from "#lib/firebase/index.js";
  import { notificationsStatus } from "#lib/components/notifications/notifications-copy.js";
  import { consent } from "#lib/stores/consent.svelte.js";
  import { notifications } from "#lib/stores/notifications.svelte.js";
  import { cn } from "#lib/utils.js";
  import type { SettingsCopy } from "#lib/i18n/settings-copy.js";
  import GoalReminders from "./GoalReminders.svelte";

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

  const toggle = "rounded-pill border px-4 py-2 text-sm font-medium transition-colors duration-150";
  const on = "border-primary bg-primary-soft text-foreground";
  const off =
    "border-border text-foreground-secondary hover:border-border-strong hover:text-foreground";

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

<div {id} tabindex="-1" class="flex max-w-[46rem] scroll-mt-24 flex-col gap-6">
  <SectionHead title={heading} lede={copy.intro} size="md" layout="stack" />

  <div class="divide-y divide-border overflow-hidden rounded-card border border-border bg-surface">
    <div class="flex flex-wrap items-center justify-between gap-4 px-4 py-4 sm:px-6">
      <span class="text-sm font-medium text-foreground">{copy.analytics}</span>
      <button
        type="button"
        aria-pressed={consent.analytics}
        onclick={toggleAnalytics}
        class={cn(toggle, "shrink-0", consent.analytics ? on : off)}
      >
        {consent.analytics ? copy.on : copy.off}
      </button>
    </div>

    <div class="flex flex-wrap items-center justify-between gap-4 px-4 py-4 sm:px-6">
      <span class="text-sm font-medium text-foreground">{copy.notifications}</span>
      <Tag tone={notifications.subscribed ? "success" : undefined}>{notificationsLabel}</Tag>
    </div>

    <GoalReminders copy={copy.reminders} onLabel={copy.on} offLabel={copy.off} />

    {#if signedIn}
      <div class="flex flex-wrap items-center gap-3 px-4 py-4 sm:px-6">
        {#if logout.genericError}
          <Notice tone="destructive" title={copy.signOutError} role="alert" aria-live="assertive" />
        {/if}
        <Button
          variant="secondary"
          size="sm"
          class="ms-auto shrink-0"
          disabled={logout.pending}
          onclick={onSignOut}
        >
          {copy.signOut}
        </Button>
      </div>
    {/if}
  </div>

  <p class="text-sm text-muted-foreground">{copy.syncNote}</p>
</div>
