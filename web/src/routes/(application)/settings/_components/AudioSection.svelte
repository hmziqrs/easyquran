<script lang="ts">
  import { onMount } from "svelte";
  import TabStrip from "@hmziqrs/brand-svelte/components/tab-strip.svelte";
  import SettingRow from "@hmziqrs/brand-svelte/blocks/app/settings/setting-row.svelte";
  import SettingsSection from "@hmziqrs/brand-svelte/blocks/app/settings/settings-section.svelte";
  import * as Select from "#lib/components/ui/select/index.js";
  import { AUDIO_CATALOGUE, reciterById } from "#lib/audio/catalogue.js";
  import { audio } from "#lib/audio/engine.svelte.js";
  import { PLAYBACK_RATES } from "#lib/audio/policy.js";
  import { getAudioCopy } from "#lib/i18n/audio-copy.js";
  import { prefs } from "#lib/stores/prefs.svelte.js";

  let { id, heading }: { id: string; heading: string } = $props();

  const copy = getAudioCopy();

  const placementOptions = $derived([
    { value: "reader", label: copy.placementReader },
    { value: "everywhere", label: copy.placementEverywhere },
  ]);

  const speedOptions = PLAYBACK_RATES.map((rate) => ({
    value: String(rate),
    label: `${rate}×`,
  }));

  const reciterOptions = AUDIO_CATALOGUE.recordings.map((recording) => ({
    value: recording.id,
    label: reciterById(recording.reciterId)?.name ?? recording.label,
  }));

  function reciterLabel(): string {
    const current = reciterOptions.find((option) => option.value === audio.preferredRecordingId);
    return current?.label ?? reciterOptions[0]?.label ?? "";
  }

  function onPlacementChange(value: string): void {
    if (value === "reader" || value === "everywhere") {
      prefs.setAudioPlayer(value);
    }
  }

  function onReciterChange(value: string): void {
    audio.setRecording(value);
  }

  function onSpeedChange(value: string): void {
    const parsed = Number(value);
    if (Number.isFinite(parsed)) audio.setRate(parsed);
  }

  onMount(() => {
    audio.hydrate();
  });
</script>

<div {id} tabindex="-1" class="scroll-mt-24 outline-none">
  <SettingsSection title={heading} description={copy.settingsDescription}>
    <SettingRow
      label={copy.placementLabel}
      description={copy.placementHint}
      orientation="horizontal"
    >
      <TabStrip
        variant="segmented"
        driver="pressed"
        label={copy.placementLabel}
        items={placementOptions}
        value={prefs.audioPlayer}
        onValueChange={onPlacementChange}
      />
    </SettingRow>

    {#if reciterOptions.length > 0}
      <SettingRow label={copy.reciter} orientation="horizontal">
        <Select.Root
          type="single"
          value={audio.preferredRecordingId ?? ""}
          onValueChange={onReciterChange}
          items={reciterOptions}
        >
          <Select.Trigger aria-label={copy.reciter} class="min-w-56">
            {reciterLabel()}
          </Select.Trigger>
          <Select.Content>
            {#each reciterOptions as option (option.value)}
              <Select.Item value={option.value} label={option.label}>{option.label}</Select.Item>
            {/each}
          </Select.Content>
        </Select.Root>
      </SettingRow>
    {/if}

    <SettingRow label={copy.speed} orientation="horizontal">
      <TabStrip
        variant="segmented"
        driver="pressed"
        label={copy.speed}
        items={speedOptions}
        value={String(audio.rate)}
        onValueChange={onSpeedChange}
      />
    </SettingRow>
  </SettingsSection>
</div>
