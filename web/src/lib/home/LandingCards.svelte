<script lang="ts">
  import { onMount } from "svelte";

  import { Container } from "#lib/components/index.js";
  import { loadQuranData, peekQuranData } from "#lib/data/quran-data-client.js";
  import type { QuranData } from "#lib/data/quran-data.js";
  import { homeCards } from "#lib/home/cards.svelte.js";
  import CardTile from "#lib/home/CardTile.svelte";
  import { yoursPageHref } from "#lib/i18n/reader.js";
  import { publicHref } from "#lib/i18n/public-href.js";
  import { appLocale } from "#lib/i18n/app-locale.js";
  import {
    reader_cards_strip_more,
    reader_cards_strip_title,
    reader_index_yours_title,
  } from "#lib/i18n/m/reader.js";

  const STRIP_LIMIT = 6;

  const locale = appLocale();
  const msgOptions = { locale };

  let mounted = $state(false);
  let quranData = $state<QuranData | undefined>(peekQuranData());

  const cards = $derived(mounted ? homeCards.list : []);
  const visibleCards = $derived(cards.slice(0, STRIP_LIMIT));
  const extraCount = $derived(Math.max(0, cards.length - visibleCards.length));
  const stripTitle = $derived(reader_cards_strip_title(undefined, msgOptions));

  onMount(() => {
    mounted = true;
    homeCards.hydrate();
    if (peekQuranData() === undefined) {
      void loadQuranData().then(
        (data) => {
          quranData = data;
        },
        () => undefined,
      );
    }
  });
</script>

{#if mounted && visibleCards.length > 0}
  <Container class="pb-12">
    <section aria-label={stripTitle} class="flex flex-col gap-4">
      <div class="flex items-baseline justify-between gap-4">
        <h2 class="text-sm font-medium text-muted-foreground">{stripTitle}</h2>
        <a
          href={publicHref(yoursPageHref())}
          data-sveltekit-preload-data="hover"
          class="text-sm text-muted-foreground transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
        >
          {#if extraCount > 0}
            {reader_cards_strip_more({ extra: extraCount }, msgOptions)}
          {:else}
            {reader_index_yours_title(undefined, msgOptions)}
          {/if}
        </a>
      </div>
      <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
        {#each visibleCards as card (card.id)}
          <CardTile {card} {quranData} />
        {/each}
      </div>
    </section>
  </Container>
{/if}
