import { signal } from "nsh";
import { Speech, type SpeechErrorCode, type SpeechSession } from "nsh-extra";
import { toast } from "shadcn-nsh/toast";

import { I18nStore, tr } from "../../stores/app";

const ERROR_COPY: Partial<Record<SpeechErrorCode, { key: string; fallback: string }>> = {
  "not-allowed": {
    key: "search_voice_denied",
    fallback: "Microphone access is blocked. Allow it in your browser settings to use voice search.",
  },
  "no-speech": { key: "search_voice_no_speech", fallback: "No speech was heard. Try again." },
};

const FAILED_COPY = {
  key: "search_voice_failed",
  fallback: "Voice search stopped. Check your microphone and try again.",
};

function voiceLang(): string {
  if (I18nStore.locale() === "ar") return "ar-SA";
  return "en-US";
}

function failureMessage(error: SpeechErrorCode): string {
  const copy = ERROR_COPY[error] ?? FAILED_COPY;
  return tr(copy.key, copy.fallback);
}

export function createVoiceSearch(onText: (text: string) => void) {
  const available = signal(false);
  const listening = signal(false);
  let session: SpeechSession | null = null;

  Speech.available().then(
    (ok) => available.set(ok),
    () => available.set(false),
  );

  function start(): void {
    let started: SpeechSession;
    try {
      started = Speech.start({ lang: voiceLang(), interim: true });
    } catch {
      toast(failureMessage("failed"));
      return;
    }
    session = started;
    listening.set(true);
    toast(tr("search_voice_listening", "Listening. Speak now."));
    started.on("result", (result) => onText(result.text));
    started.on("end", (end) => {
      listening.set(false);
      session = null;
      if (end.error !== null && end.error !== undefined) toast(failureMessage(end.error));
    });
  }

  function toggle(): void {
    if (session !== null) {
      session.stop();
      return;
    }
    start();
  }

  return { available, listening, toggle };
}
