<script lang="ts">
  import { onMount } from "svelte";
  import { authState } from "#lib/auth/auth-state.svelte.js";
  import AuthTopBar from "#lib/auth/components/AuthTopBar.svelte";
  import { installPurgeHook } from "#lib/auth/purge-hook.js";
  import { getAuthCopy } from "#lib/i18n/auth-copy.js";
  import { footer_read_quran } from "#lib/i18n/m/chrome.js";

  let { children } = $props();

  const copy = getAuthCopy();
  const readQuranLabel = footer_read_quran(undefined, { locale: copy.locale });

  onMount(() => {
    installPurgeHook(authState);
    authState.hydrate({ force: true });
  });
</script>

<div class="flex min-h-dvh flex-col bg-background" lang={copy.locale} dir={copy.direction}>
  <AuthTopBar locale={copy.locale} readLabel={readQuranLabel} />
  <div class="flex flex-1 items-center justify-center px-4 py-8 sm:px-8">
    <main id="main" tabindex="-1" class="w-full max-w-[420px]">{@render children()}</main>
  </div>
</div>
