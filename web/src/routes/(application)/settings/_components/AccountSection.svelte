<script lang="ts">
  import { OutlineCard, SectionHead } from "@hmziqrs/brand-svelte";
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
</script>

<div {id} tabindex="-1" class="flex max-w-[46rem] scroll-mt-24 flex-col gap-6">
  <SectionHead title={heading} lede={copy.intro} size="md" layout="stack" />

  <OutlineCard class="bg-surface">
    {#if signedIn}
      <div class="flex flex-wrap items-center justify-between gap-4">
        <div class="flex min-w-0 flex-col gap-1">
          <span class="text-sm font-medium text-foreground">{copy.signedInHeading}</span>
          {#if user?.name}
            <p class="text-sm text-muted-foreground">{copy.signedInAs(user.name)}</p>
          {/if}
          {#if user?.email}
            <p class="text-sm text-muted-foreground">{user.email}</p>
          {/if}
        </div>
        <Button variant="secondary" size="sm" href={accountHref} class="shrink-0">
          {copy.open}
        </Button>
      </div>
    {:else}
      <div class="flex flex-wrap items-center justify-between gap-4">
        <p class="max-w-[50ch] min-w-0 text-sm text-muted-foreground">
          {copy.signedOutNote}
        </p>
        <Button
          variant="primary"
          size="sm"
          class="shrink-0"
          onclick={() => authModal.show("login")}
        >
          {copy.signIn}
        </Button>
      </div>
    {/if}
  </OutlineCard>

  <p class="text-sm text-muted-foreground">{copy.deviceNote}</p>
</div>
