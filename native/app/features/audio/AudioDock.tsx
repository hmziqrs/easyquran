import { Text, View } from "nsh";
import { EqAudio } from "eq-native";
import { NativeActionMenu, NativeIconButton, PlatformMaterial, PlatformSlider } from "../../ui";
import { tr } from "../../stores/app";
import { surahInfo, trArgs } from "../reader/data";
import { AudioStore, currentAyah, seekTo, setRate, step, stepSurah, stop, togglePlay } from "./player";
import { RepeatSheet } from "./RepeatSheet";
import { RepeatSheetState } from "./sheet";

function nowPlaying(): string {
  const entry = currentAyah();
  if (entry === null) return "";
  const name = surahInfo(entry.surah)?.transliteration ?? String(entry.surah);
  return `${name} · ${entry.surah}:${entry.ayah}`;
}

function statusLine(): string {
  if (AudioStore.retrying()) return tr("audio_retrying", "Retrying…");
  if (AudioStore.error() !== null) return tr("audio_error", "Audio couldn't play.");
  if (AudioStore.state() === "loading") return tr("audio_loading", "Loading…");
  const repeat = AudioStore.repeatStep();
  if (repeat !== null) {
    return trArgs("audio_repeat_progress", "{ordinal} of {total}", { ordinal: repeat.ordinal, total: repeat.total });
  }
  return tr("audio_now_playing", "Now playing");
}

function playing(): boolean {
  const state = AudioStore.state();
  return state === "playing" || state === "loading";
}

function rateLabel(rate: number): string {
  return `${rate}×`;
}

export function AudioDock() {
  const rates = EqAudio.playbackRates();
  return (
    <>
      <If when={AudioStore.queue() !== null}>
        <PlatformMaterial
          material="headerView"
          role="chrome"
          class="mx-2 mb-2 gap-1 rounded-2xl px-3 py-2"
          testID="audio-dock"
        >
          <View class="flex-row items-center gap-2">
            <View class="flex-1">
              <Text class="text-sm font-semibold text-foreground" testID="audio-now-playing">
                {nowPlaying()}
              </Text>
              <Text class="text-xs text-muted-foreground">
                {statusLine()}
              </Text>
            </View>
            <NativeIconButton
              symbol="backward.end.fill"
              label={tr("audio_previous_surah", "Previous surah")}
              onPress={() => stepSurah(false)}
            />
            <NativeIconButton symbol="backward.fill" label={tr("audio_previous", "Previous")} onPress={() => step(false)} />
            <NativeIconButton
              symbol={playing() ? "pause.fill" : "play.fill"}
              label={playing() ? tr("audio_pause", "Pause") : tr("audio_play", "Play")}
              prominent
              testID="audio-toggle"
              onPress={() => togglePlay()}
            />
            <NativeIconButton symbol="forward.fill" label={tr("audio_next", "Next")} onPress={() => step(true)} />
            <NativeIconButton
              symbol="forward.end.fill"
              label={tr("audio_next_surah", "Next surah")}
              onPress={() => stepSurah(true)}
            />
          </View>
          <View class="flex-row items-center gap-2">
            <If when={AudioStore.position().duration > 0}>
              <PlatformSlider
                class="flex-1"
                value={AudioStore.position().current}
                min={0}
                max={AudioStore.position().duration}
                label={tr("audio_seek", "Seek")}
                onChange={(value) => seekTo(value)}
              />
            </If>
            <NativeActionMenu
              symbol="speedometer"
              label={tr("audio_speed", "Speed")}
              title={tr("audio_speed", "Speed")}
              items={rates.map((rate) => ({ title: rateLabel(rate), checked: rate === AudioStore.rate() }))}
              onSelect={(choice) => {
                const rate = rates[choice.index];
                if (rate !== undefined) setRate(rate);
              }}
            />
            <NativeIconButton
              symbol="repeat"
              label={tr("audio_repeat_title", "Repeat")}
              testID="audio-repeat"
              onPress={() => {
                const entry = currentAyah();
                RepeatSheetState.show(entry === null ? null : { surah: entry.surah, from: entry.ayah, to: entry.ayah });
              }}
            />
            <NativeIconButton symbol="xmark" label={tr("audio_collapse", "Close player")} testID="audio-close" onPress={() => stop()} />
          </View>
        </PlatformMaterial>
      </If>
      <If when={RepeatSheetState.open()}>
        <RepeatSheet />
      </If>
    </>
  );
}
