import { onDestroy, onMount } from "svelte";

import type { UiLocale } from "#lib/i18n/locales.js";
import {
  search_voice_denied,
  search_voice_failed,
  search_voice_listening,
  search_voice_no_speech,
  search_voice_privacy,
  search_voice_start,
  search_voice_stop,
} from "#lib/i18n/m/search.js";
import { getLocale } from "#lib/paraglide/runtime.js";
import {
  browserSpeechConstructor,
  createVoiceRecognizer,
  voiceLang,
  type SpeechRecognitionCtor,
  type VoiceFailure,
  type VoiceRecognizer,
} from "#lib/search/voice/recognition.js";

type Status = "idle" | "listening" | VoiceFailure;

export interface VoiceSearch {
  readonly supported: boolean;
  readonly listening: boolean;
  readonly label: string;
  readonly message: string;
  readonly privacy: string;
  toggle(): void;
}

export function createVoiceSearch(onTranscript: (text: string) => void): VoiceSearch {
  const locale = getLocale();
  const text = (message: (inputs?: undefined, options?: { locale?: UiLocale }) => string): string =>
    message(undefined, { locale });
  const start = text(search_voice_start);
  const stop = text(search_voice_stop);
  const privacy = text(search_voice_privacy);
  const messages: Record<Status, string> = {
    idle: "",
    listening: text(search_voice_listening),
    denied: text(search_voice_denied),
    "no-speech": text(search_voice_no_speech),
    failed: text(search_voice_failed),
  };

  let supported = $state(false);
  let status = $state<Status>("idle");
  let ctor: SpeechRecognitionCtor | null = null;
  let recognizer: VoiceRecognizer | null = null;

  onMount(() => {
    ctor = browserSpeechConstructor();
    supported = ctor !== null;
  });

  onDestroy(() => {
    recognizer?.abort();
    recognizer = null;
  });

  function listen(): void {
    if (ctor === null) return;
    recognizer?.abort();
    status = "listening";
    const active: VoiceRecognizer = createVoiceRecognizer(ctor, voiceLang(locale), {
      onTranscript: (transcript) => {
        if (recognizer !== active) return;
        status = "idle";
        onTranscript(transcript);
      },
      onFailure: (failure) => {
        if (recognizer !== active) return;
        status = failure;
      },
      onEnd: () => {
        if (recognizer !== active) return;
        if (status === "listening") status = "no-speech";
      },
    });
    recognizer = active;
    active.start();
  }

  return {
    get supported() {
      return supported;
    },
    get listening() {
      return status === "listening";
    },
    get label() {
      return status === "listening" ? stop : start;
    },
    get message() {
      return messages[status];
    },
    privacy,
    toggle() {
      if (status === "listening") recognizer?.stop();
      else listen();
    },
  };
}
