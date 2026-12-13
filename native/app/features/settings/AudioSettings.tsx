import type { JSX } from "nsh";
import { List, Text, View } from "nsh";
import { EqAudio } from "eq-native";

import { AudioStore, tr } from "../../stores/app";
import { Intro, PressRow, Section } from "./kit";
import { prefs, updatePrefs } from "./prefs";
import { asList, str, type Json } from "./shape";

interface Recording {
  id: string;
  title: string;
  note: string | null;
}

function reciterNames(): Map<string, string> {
  const names = new Map<string, string>();
  for (const reciter of asList(EqAudio.reciters())) {
    const id = str(reciter, "id");
    const name = str(reciter, "name");
    if (id !== null && name !== null) names.set(id, name);
  }
  return names;
}

function toRecording(entry: Json, names: Map<string, string>): Recording | null {
  const id = str(entry, "id");
  if (id === null) return null;
  const reciter = str(entry, "reciterId");
  const name = reciter === null ? undefined : names.get(reciter);
  const label = str(entry, "label");
  return { id, title: name ?? label ?? id, note: name === undefined ? null : label };
}

export function recordings(): Recording[] {
  const names = reciterNames();
  const out: Recording[] = [];
  for (const entry of asList(EqAudio.recordings())) {
    const recording = toRecording(entry, names);
    if (recording !== null) out.push(recording);
  }
  return out;
}

function chosenRecording(): string | null {
  return prefs().reciter ?? AudioStore.defaultRecordingId();
}

function Header(): JSX.Element {
  return (
    <View class="gap-3 px-4 pb-2 pt-4">
      <Intro text={tr("native_settings_audio_intro", "Choose the recitation the reader plays.")} />
      <Text role="header" class="px-1 text-xs font-semibold uppercase text-muted-foreground">
        {tr("native_settings_reciter", "Reciter")}
      </Text>
    </View>
  );
}

export function AudioSettings(): JSX.Element {
  const list = recordings();
  if (!AudioStore.enabled() || list.length === 0) {
    return (
      <View class="flex-1 bg-background p-4" testID="settings-audio">
        <Section note={tr("native_settings_audio_off", "Audio isn't available in this build.")} />
      </View>
    );
  }
  return (
    <List
      class="flex-1 bg-background"
      testID="settings-audio"
      each={list}
      keyExtractor={(item) => item.id}
      header={Header}
    >
      {(item) => (
        <View class="px-4">
          <PressRow
            title={item().title}
            note={item().note}
            checked={chosenRecording() === item().id}
            testID={`reciter-${item().id}`}
            onPress={() => updatePrefs({ reciter: item().id })}
          />
        </View>
      )}
    </List>
  );
}
