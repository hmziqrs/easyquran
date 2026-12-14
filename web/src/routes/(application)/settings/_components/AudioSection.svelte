<script lang="ts">
  import { onMount } from "svelte";
  import { Segmented, SettingRow, SettingsSection } from "@hmziqrs/brand-svelte";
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
      <Segmented
        label={copy.placementLabel}
        options={placementOptions}
        value={prefs.audioPlayer}
        onValueChange={onPlacementChange}
      />
    </SettingRow>

    {#if reciterOptions.length > 0}
      <SettingRow label={copy.reciter} orientation="horizontal">
        <Segmented
          label={copy.reciter}
          options={reciterOptions}
          value={audio.preferredRecordingId ?? ""}
          onValueChange={onReciterChange}
        />
      </SettingRow>
    {/if}

    <SettingRow label={copy.speed} orientation="horizontal">
      <Segmented
        label={copy.speed}
        options={speedOptions}
        value={String(audio.rate)}
        onValueChange={onSpeedChange}
      />
    </SettingRow>
  </SettingsSection>
</div>
