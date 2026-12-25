<script lang="ts">
  import { Icon } from "#lib/components/icon/index.js";
  import { createVoiceSearch } from "./voice-search.svelte";

  let { onTranscript }: { onTranscript: (text: string) => void } = $props();

  const voice = createVoiceSearch((text) => onTranscript(text));
</script>

{#if voice.supported}
  <div class="flex flex-col gap-2">
    <div class="flex flex-wrap items-center gap-2">
      <button
        type="button"
        onclick={voice.toggle}
        class="inline-flex h-9 items-center gap-2 rounded-control border border-border px-3 text-xs text-foreground-secondary transition-colors hover:border-border-strong hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
      >
        <Icon name="mic" size={14} class={voice.listening ? "text-primary" : ""} />
        <span>{voice.label}</span>
      </button>
      <p role="status" aria-live="polite" class="min-w-0 text-xs text-foreground-secondary">
        {voice.message}
      </p>
    </div>
    <p class="text-xs text-muted-foreground">{voice.privacy}</p>
  </div>
{/if}
