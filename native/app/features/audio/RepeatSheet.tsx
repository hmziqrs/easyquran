import { signal, Text, untracked, View } from "nsh";
import { EqAudio } from "eq-native";
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from "shadcn-nsh/sheet";
import { NativeIconButton, PlatformButton, PlatformPopup } from "../../ui";
import { tr } from "../../stores/app";
import { asRecord, num, surahInfo, trArgs } from "../reader/data";
import {
  AudioStore,
  currentAyah,
  deletePreset,
  presets,
  recordings,
  savePreset,
  setRecording,
  startRepeat,
  stopRepeat,
  type RepeatPreset,
} from "./player";
import { RepeatSheetState, type RepeatSeed } from "./sheet";

interface Bounds {
  min: number;
  max: number;
}

function limitOf(key: string, fallback: Bounds): Bounds {
  const record = asRecord(asRecord(EqAudio.limits())?.[key] ?? null);
  if (record === null) return fallback;
  return { min: num(record, "min"), max: num(record, "max") };
}

function StepperRow(props: { label: string; value: number; bounds: Bounds; step?: number; testID: string; onChange: (value: number) => void }) {
  const delta = (): number => props.step ?? 1;
  return (
    <View class="flex-row items-center justify-between gap-2 py-1">
      <Text class="flex-1 text-sm text-foreground">{props.label}</Text>
      <NativeIconButton
        symbol="minus"
        label={`${props.label} −`}
        testID={`${props.testID}-minus`}
        onPress={() => props.onChange(Math.max(props.bounds.min, props.value - delta()))}
      />
      <Text class="w-14 text-center text-base font-semibold text-foreground" testID={`${props.testID}-value`}>
        {String(props.value)}
      </Text>
      <NativeIconButton
        symbol="plus"
        label={`${props.label} +`}
        testID={`${props.testID}-plus`}
        onPress={() => props.onChange(Math.min(props.bounds.max, props.value + delta()))}
      />
    </View>
  );
}

function initialSeed(): RepeatSeed {
  const seeded = RepeatSheetState.seed();
  if (seeded !== null) return seeded;
  const entry = currentAyah();
  if (entry !== null) return { surah: entry.surah, from: entry.ayah, to: entry.ayah };
  return { surah: 1, from: 1, to: 1 };
}

function presetLabel(preset: RepeatPreset): string {
  return `${preset.name} · ${preset.input.surah}:${preset.input.from}–${preset.input.to}`;
}

export function RepeatSheet() {
  const seed = untracked(initialSeed);
  const surah = signal(seed.surah);
  const from = signal(seed.from);
  const to = signal(seed.to);
  const ayahRepeat = signal(3);
  const setRepeat = signal(1);
  const delayMs = signal(0);
  const invalid = signal(false);
  const presetList = signal<RepeatPreset[]>(presets());
  const ayahBounds = (): Bounds => ({ min: 1, max: surahInfo(surah())?.ayahCount ?? 1 });
  const ayahLimit = limitOf("ayahRepeat", { min: 1, max: 20 });
  const setLimit = limitOf("setRepeat", { min: 1, max: 20 });
  const delayLimit = limitOf("delayMs", { min: 0, max: 10000 });
  const recs = recordings();
  const recIndex = (): number => recs.findIndex((rec) => rec.id === AudioStore.recordingId());
  const input = () => ({
    surah: surah(),
    from: from(),
    to: to(),
    ayahRepeat: ayahRepeat(),
    setRepeat: setRepeat(),
    delayMs: delayMs(),
  });
  const begin = (): void => {
    const ok = startRepeat(input());
    invalid.set(!ok);
    if (ok) RepeatSheetState.hide();
  };
  const load = (preset: RepeatPreset): void => {
    surah.set(preset.input.surah);
    from.set(preset.input.from);
    to.set(preset.input.to);
    ayahRepeat.set(preset.input.ayahRepeat ?? 1);
    setRepeat.set(preset.input.setRepeat ?? 1);
    delayMs.set(preset.input.delayMs ?? 0);
  };
  const progress = (): string => {
    const current = AudioStore.repeatStep();
    if (current === null) return "";
    return trArgs("audio_repeat_progress", "{ordinal} of {total}", { ordinal: current.ordinal, total: current.total });
  };
  return (
    <Sheet open={RepeatSheetState.open()} onOpenChange={(open) => {
        if (!open) RepeatSheetState.hide();
      }}>
      <SheetContent side="bottom" testID="repeat-sheet">
        <SheetHeader>
          <SheetTitle>{tr("audio_repeat_title", "Repeat")}</SheetTitle>
          <SheetDescription>{tr("audio_repeat_awake", "The screen stays on while repeating.")}</SheetDescription>
        </SheetHeader>
        <View class="gap-3 p-4">
          <If when={recs.length > 0}>
            <PlatformPopup
              items={recs.map((rec) => rec.label)}
              selected={Math.max(0, recIndex())}
              label={tr("audio_now_playing", "Reciter")}
              onChange={(index) => {
                const rec = recs[index];
                if (rec !== undefined) setRecording(rec.id);
              }}
            />
          </If>
          <Text class="text-sm font-semibold text-foreground">
            {trArgs("audio_repeat_verse", "Surah {surah}", { surah: surahInfo(surah())?.transliteration ?? String(surah()) })}
          </Text>
          <StepperRow
            label={tr("audio_repeat_from", "From")}
            value={from()}
            bounds={ayahBounds()}
            testID="repeat-from"
            onChange={(value) => {
              from.set(value);
              if (to() < value) to.set(value);
            }}
          />
          <StepperRow
            label={tr("audio_repeat_to", "To")}
            value={to()}
            bounds={{ min: from(), max: ayahBounds().max }}
            testID="repeat-to"
            onChange={(value) => to.set(value)}
          />
          <StepperRow
            label={tr("audio_repeat_ayah_count", "Repeat each ayah")}
            value={ayahRepeat()}
            bounds={ayahLimit}
            testID="repeat-ayah"
            onChange={(value) => ayahRepeat.set(value)}
          />
          <StepperRow
            label={tr("audio_repeat_set_count", "Repeat the set")}
            value={setRepeat()}
            bounds={setLimit}
            testID="repeat-set"
            onChange={(value) => setRepeat.set(value)}
          />
          <StepperRow
            label={tr("audio_repeat_delay", "Pause between (ms)")}
            value={delayMs()}
            bounds={delayLimit}
            step={500}
            testID="repeat-delay"
            onChange={(value) => delayMs.set(value)}
          />
          <If when={invalid()}>
            <Text class="text-sm text-destructive">{tr("audio_repeat_invalid", "That range can't be repeated.")}</Text>
          </If>
          <If when={AudioStore.repeating()}>
            <Text class="text-sm text-muted-foreground">{progress()}</Text>
          </If>
          <View class="flex-row gap-2">
            <PlatformButton
              class="flex-1"
              title={tr("audio_repeat_start", "Start")}
              symbol="repeat"
              testID="repeat-start"
              onPress={begin}
            />
            <If when={AudioStore.repeating()}>
              <PlatformButton class="flex-1" variant="gray" title={tr("audio_repeat_stop", "Stop")} onPress={() => stopRepeat()} />
            </If>
          </View>
          <Text class="pt-2 text-sm font-semibold text-foreground">{tr("audio_presets", "Presets")}</Text>
          <Each of={presetList()} key={(preset) => preset.id}>
            {(preset) => (
              <View class="flex-row items-center gap-2">
                <Text class="flex-1 text-sm text-foreground">{presetLabel(preset())}</Text>
                <PlatformButton variant="plain" title={tr("audio_preset_load", "Load")} onPress={() => load(preset())} />
                <NativeIconButton
                  symbol="trash"
                  label={tr("audio_preset_delete", "Delete preset")}
                  onPress={() => presetList.set(deletePreset(preset().id))}
                />
              </View>
            )}
          </Each>
          <PlatformButton
            variant="tinted"
            title={tr("audio_preset_save", "Save as preset")}
            onPress={() => presetList.set(savePreset(`${surahInfo(surah())?.transliteration ?? surah()} ${from()}–${to()}`, input()))}
          />
        </View>
      </SheetContent>
    </Sheet>
  );
}
