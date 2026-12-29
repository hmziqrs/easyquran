<script lang="ts">
  import { goto } from "$app/navigation";
  import { onMount } from "svelte";
  import { Container } from "#lib/components/index.js";
  import AuthTopBar from "#lib/auth/components/AuthTopBar.svelte";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import { installPurgeHook } from "#lib/auth/purge-hook.js";
  import { protectedRouteRedirect } from "#lib/auth/route-guard.js";
  import { getAccountCopy } from "#lib/i18n/account-copy.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { footer_read_quran } from "#lib/i18n/m/chrome.js";

  let { children } = $props();
  let ready = $state(false);

  const copy = getAccountCopy();
  const readQuranLabel = footer_read_quran(undefined, { locale: copy.locale });

  async function hydrateRouteAuth(): Promise<void> {
    installPurgeHook(authState);
    authState.hydrate({ force: true });
    await authState.probe();
    const target = protectedRouteRedirect(authState.status);
    if (target) {
      await goto(publicHref(target), { replace: true });
      return;
    }
    ready = true;
  }

  onMount(() => {
    void hydrateRouteAuth();
  });
</script>

<svelte:head>
  <title>{copy.pageTitle}</title>
  <meta name="robots" content="noindex, follow" />
</svelte:head>

<div class="flex min-h-dvh flex-col bg-background" lang={copy.locale} dir={copy.direction}>
  <AuthTopBar locale={copy.locale} readLabel={readQuranLabel} />

  <main id="main" tabindex="-1" class="flex flex-1 flex-col">
    <Container width="narrow" class="py-16">
      {#if ready}
        {@render children()}
      {:else}
        <p class="text-center text-sm text-muted-foreground" role="status" aria-live="polite">
          {copy.checkingSession}
        </p>
      {/if}
    </Container>
  </main>
</div>
