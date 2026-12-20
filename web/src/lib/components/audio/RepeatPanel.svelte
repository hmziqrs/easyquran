<script lang="ts">
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import Notice from "@hmziqrs/brand-svelte/components/notice.svelte";
  import { audio } from "#lib/audio/engine.svelte.js";
  import { REPEAT_LIMITS } from "#lib/audio/policy.js";
  import {
    MAX_REPEAT_PRESETS,
    addPreset,
    loadRepeatPresets,
    normalizePlan,
    removePreset,
    saveRepeatPresets,
    type RepeatPreset,
  } from "#lib/audio/repeat.js";
  import { getAudioCopy } from "#lib/i18n/audio-copy.js";
  import { newEntityId } from "#lib/sync/ids.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import { Label } from "#lib/components/ui/label/index.js";
  import AudioIconButton from "./AudioIconButton.svelte";

  let {
    surah,
    ayahCount,
    recordingId,
  }: { surah: number; ayahCount: number; recordingId: string } = $props();

  const copy = getAudioCopy();
  let from = $state(1);
  let to = $state(3);
  let ayahRepeat = $state(1);
  let setRepeat = $state(1);
  let delayMs = $state(500);
  let presetName = $state("");
  let presets = $state<RepeatPreset[]>(loadRepeatPresets());
  let message = $state<string | null>(null);

  const plan = $derived(
    normalizePlan({ surah, from, to, ayahRepeat, setRepeat, delayMs }, ayahCount),
  );
  const surahPresets = $derived(presets.filter((preset) => preset.surah === surah));
  const running = $derived(audio.repeatStep !== null);
  const progress = $derived.by(() => {
    if (audio.repeatStep === null) return null;
    return copy.repeatProgress(
      audio.repeatStep.ayah,
      audio.repeatStep.pass,
      audio.repeatStep.passes,
    );
  });

  $effect(() => {
    const request = audio.repeatRequest;
    if (request === null) return;
    from = request.from;
    to = request.to;
  });

  function start(): void {
    if (plan === null) {
      message = copy.repeatInvalid;
      return;
    }
    message = audio.startRepeat(recordingId, plan, ayahCount) ? null : copy.repeatInvalid;
  }

  function savePreset(): void {
    const name = presetName.trim();
    if (name.length === 0) return;
    if (presets.length >= MAX_REPEAT_PRESETS) {
      message = copy.presetFull;
      return;
    }
    const preset: RepeatPreset = {
      id: newEntityId(),
      name,
      surah,
      from,
      to,
      ayahRepeat,
      setRepeat,
      delayMs,
    };
    presets = addPreset(presets, preset);
    presetName = "";
    message = saveRepeatPresets(presets) ? null : copy.presetFailed;
  }

  function loadPreset(preset: RepeatPreset): void {
    from = preset.from;
    to = preset.to;
    ayahRepeat = preset.ayahRepeat;
    setRepeat = preset.setRepeat;
    delayMs = preset.delayMs;
  }

  function deletePreset(id: string): void {
    presets = removePreset(presets, id);
    message = saveRepeatPresets(presets) ? null : copy.presetFailed;
  }
</script>

<section aria-labelledby="audio-repeat-title" class="flex flex-col gap-4">
  <h3 id="audio-repeat-title" class="sr-only">{copy.repeatTitle}</h3>

  <div class="grid grid-cols-2 gap-3">
    <div class="flex flex-col gap-1">
      <Label for="audio-repeat-from" class="text-xs text-muted-foreground">{copy.repeatFrom}</Label>
      <Input
        id="audio-repeat-from"
        type="number"
        min={1}
        max={ayahCount}
        step={1}
        bind:value={from}
        class="tabular-nums"
      />
    </div>
    <div class="flex flex-col gap-1">
      <Label for="audio-repeat-to" class="text-xs text-muted-foreground">{copy.repeatTo}</Label>
      <Input
        id="audio-repeat-to"
        type="number"
        min={1}
        max={ayahCount}
        step={1}
        bind:value={to}
        class="tabular-nums"
      />
    </div>
    <div class="flex flex-col gap-1">
      <Label for="audio-repeat-ayah" class="text-xs text-muted-foreground">
        {copy.repeatAyahCount}
      </Label>
      <Input
        id="audio-repeat-ayah"
        type="number"
        min={REPEAT_LIMITS.ayahRepeat.min}
        max={REPEAT_LIMITS.ayahRepeat.max}
        step={1}
        bind:value={ayahRepeat}
        class="tabular-nums"
      />
    </div>
    <div class="flex flex-col gap-1">
      <Label for="audio-repeat-set" class="text-xs text-muted-foreground">
        {copy.repeatSetCount}
      </Label>
      <Input
        id="audio-repeat-set"
        type="number"
        min={REPEAT_LIMITS.setRepeat.min}
        max={REPEAT_LIMITS.setRepeat.max}
        step={1}
        bind:value={setRepeat}
        class="tabular-nums"
      />
    </div>
  </div>

  <div class="flex flex-col gap-1">
    <Label for="audio-repeat-delay" class="text-xs text-muted-foreground">{copy.repeatDelay}</Label>
    <Input
      id="audio-repeat-delay"
      type="number"
      min={REPEAT_LIMITS.delayMs.min}
      max={REPEAT_LIMITS.delayMs.max}
      step={100}
      bind:value={delayMs}
      class="tabular-nums"
    />
  </div>

  <div class="flex items-center gap-2">
    {#if running}
      <Button variant="quiet" size="sm" onclick={() => audio.stopRepeat()} class="w-full rounded-control">
        {copy.repeatStop}
      </Button>
    {:else}
      <Button
        variant="primary"
        size="sm"
        onclick={start}
        disabled={plan === null}
        class="w-full rounded-control"
      >
        {copy.repeatStart}
      </Button>
    {/if}
  </div>

  {#if progress}
    <p
      aria-live="polite"
      class="rounded-control border border-brand/30 bg-brand/10 px-3 py-2 text-xs font-medium text-brand-ink"
    >
      {progress}
    </p>
  {/if}

  {#if message}
    <Notice tone="warning" title={message} />
  {/if}

  <p class="text-xs text-muted-foreground">{copy.repeatAwake}</p>

  <div class="flex flex-col gap-3 border-t border-border pt-4">
    <h4 class="text-sm font-medium text-foreground">{copy.presets}</h4>

    {#if surahPresets.length > 0}
      <ul class="flex flex-col gap-2">
        {#each surahPresets as preset (preset.id)}
          <li class="flex items-center gap-2 rounded-control border border-border px-3 py-2">
            <button
              type="button"
              onclick={() => loadPreset(preset)}
              class="min-w-0 flex-1 truncate text-start text-sm text-foreground transition-colors hover:text-brand-ink focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus-ring"
            >
              {preset.name}
            </button>
            <Button variant="ghost" size="sm" class="rounded-control" onclick={() => loadPreset(preset)}>
              {copy.presetLoad}
            </Button>
            <AudioIconButton label={copy.presetDelete} onclick={() => deletePreset(preset.id)}>
              <Trash2 class="size-4" aria-hidden="true" />
            </AudioIconButton>
          </li>
        {/each}
      </ul>
    {/if}

    <form
      class="flex items-center gap-2"
      onsubmit={(event) => {
        event.preventDefault();
        savePreset();
      }}
    >
      <Label for="audio-preset-name" class="sr-only">{copy.presetName}</Label>
      <Input
        id="audio-preset-name"
        bind:value={presetName}
        maxlength={60}
        placeholder={copy.presetName}
        class="min-w-0 flex-1"
      />
      <Button
        type="submit"
        variant="quiet"
        size="sm"
        class="rounded-control"
        disabled={presetName.trim().length === 0}
      >
        {copy.presetSave}
      </Button>
    </form>
  </div>
</section>
