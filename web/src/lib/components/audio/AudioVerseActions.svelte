<script lang="ts">
  import { audio } from "#lib/audio/engine.svelte.js";
  import { defaultRecordingId } from "#lib/audio/catalogue.js";
  import { getAudioCopy } from "#lib/i18n/audio-copy.js";
  import { Icon } from "#lib/components/icon/index.js";
  import { Tooltip, TooltipTrigger, TooltipContent } from "#lib/components/ui/tooltip/index.js";
  import { DropdownMenuItem } from "#lib/components/ui/dropdown-menu/index.js";

  let {
    surah,
    ayah,
    ayahCount,
    variant,
    class: className = "",
  }: {
    surah: number;
    ayah: number;
    ayahCount: number;
    variant: "button" | "menu";
    class?: string;
  } = $props();

  const copy = getAudioCopy();

  function playFromHere(): void {
    const recordingId = audio.preferredRecordingId;
    if (recordingId === undefined || ayahCount < ayah) return;
    audio.playQueue(recordingId, [{ surah, from: ayah, to: ayahCount }]);
  }

  function repeatVerse(): void {
    audio.requestRepeat(surah, ayah, ayah);
  }
</script>

{#if defaultRecordingId() !== undefined}
  {#if variant === "button"}
    <Tooltip>
      <TooltipTrigger>
        {#snippet child({ props })}
          <button
            {...props}
            type="button"
            class={className}
            aria-label={copy.playFromHere}
            onclick={playFromHere}
          >
            <Icon name="play" size={16} />
          </button>
        {/snippet}
      </TooltipTrigger>
      <TooltipContent>{copy.playFromHere}</TooltipContent>
    </Tooltip>
  {:else}
    <DropdownMenuItem class={className} onSelect={repeatVerse}>
      <Icon name="arrows-clockwise" size={16} class="shrink-0 text-muted-foreground" />
      {copy.repeatVerse}
    </DropdownMenuItem>
  {/if}
{/if}
