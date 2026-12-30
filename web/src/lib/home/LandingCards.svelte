<script lang="ts">
  import { onMount, type Component } from "svelte";

  import { HOME_CARDS_STORAGE_KEY, mayHaveHomeCards } from "#lib/home/cards-presence.js";
  import { onStorageKey } from "#lib/storage/index.js";

  let Strip = $state<Component | null>(null);

  async function loadStrip(): Promise<void> {
    Strip ??= (await import("./LandingCardsStrip.svelte")).default as Component;
  }

  onMount(() => {
    if (mayHaveHomeCards()) void loadStrip();
    return onStorageKey(HOME_CARDS_STORAGE_KEY, () => void loadStrip());
  });
</script>

{#if Strip}
  <Strip />
{/if}
