<script lang="ts">
  import Pause from "@lucide/svelte/icons/pause";
  import Play from "@lucide/svelte/icons/play";
  import { audio } from "#lib/audio/engine.svelte.js";
  import { defaultRecordingId } from "#lib/audio/catalogue.js";
  import { getAudioCopy } from "#lib/i18n/audio-copy.js";
  import { cn } from "#lib/utils.js";

  let { surah, ayahCount }: { surah: number; ayahCount: number } = $props();

  const copy = getAudioCopy();
  const activeHere = $derived(
    audio.item?.surah === surah && (audio.status === "playing" || audio.status === "loading"),
  );

  function toggleSurah(): void {
    if (activeHere) {
      audio.pause();
      return;
    }
    const recordingId = audio.preferredRecordingId;
    if (recordingId === undefined || ayahCount < 1) return;
    audio.playQueue(recordingId, [{ surah, from: 1, to: ayahCount }]);
  }
</script>

{#if defaultRecordingId() !== undefined}
  <button
    type="button"
    onclick={toggleSurah}
    aria-pressed={activeHere}
    class={cn(
      "inline-flex h-8 items-center gap-2 rounded-control border px-3 text-sm font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring",
      activeHere
        ? "border-brand/30 bg-brand/10 text-brand-ink hover:bg-brand/15"
        : "border-border text-foreground hover:bg-foreground/5",
    )}
  >
    {#if activeHere}
      <Pause class="size-4 shrink-0" aria-hidden="true" />
      <span>{copy.pause}</span>
    {:else}
      <Play class="size-4 shrink-0" aria-hidden="true" />
      <span>{copy.playSurah}</span>
    {/if}
  </button>
{/if}
