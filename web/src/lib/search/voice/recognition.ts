export interface SpeechAlternativeLike {
  readonly transcript: string;
}

export interface SpeechResultLike {
  readonly isFinal: boolean;
  readonly [index: number]: SpeechAlternativeLike | undefined;
}

export interface SpeechResultListLike {
  readonly length: number;
  readonly [index: number]: SpeechResultLike | undefined;
}

export interface SpeechResultEventLike {
  readonly resultIndex: number;
  readonly results: SpeechResultListLike;
}

export interface SpeechErrorEventLike {
  readonly error: string;
}

export interface SpeechRecognitionLike {
  lang: string;
  continuous: boolean;
  interimResults: boolean;
  maxAlternatives: number;
  onresult: ((event: SpeechResultEventLike) => void) | null;
  onerror: ((event: SpeechErrorEventLike) => void) | null;
  onend: (() => void) | null;
  start(): void;
  stop(): void;
  abort(): void;
}

export type SpeechRecognitionCtor = new () => SpeechRecognitionLike;

export type VoiceFailure = "denied" | "no-speech" | "failed";

export interface VoiceHandlers {
  readonly onTranscript: (text: string) => void;
  readonly onFailure: (failure: VoiceFailure) => void;
  readonly onEnd: () => void;
}

export interface VoiceRecognizer {
  start(): void;
  stop(): void;
  abort(): void;
}

declare global {
  interface Window {
    SpeechRecognition?: SpeechRecognitionCtor;
    webkitSpeechRecognition?: SpeechRecognitionCtor;
  }
}

type SpeechGlobals = Pick<Window, "SpeechRecognition" | "webkitSpeechRecognition">;

export function resolveSpeechConstructor(scope: SpeechGlobals): SpeechRecognitionCtor | null {
  return scope.SpeechRecognition ?? scope.webkitSpeechRecognition ?? null;
}

export function browserSpeechConstructor(): SpeechRecognitionCtor | null {
  if (globalThis.window === undefined) return null;
  return resolveSpeechConstructor(window);
}

export function voiceLang(locale: string): string {
  return locale === "ar" ? "ar-SA" : "en-US";
}

export function failureFor(code: string): VoiceFailure | null {
  if (code === "aborted") return null;
  if (code === "not-allowed" || code === "service-not-allowed") return "denied";
  if (code === "no-speech") return "no-speech";
  return "failed";
}

export function finalTranscript(event: SpeechResultEventLike): string {
  const parts: string[] = [];
  for (let i = event.resultIndex; i < event.results.length; i += 1) {
    const result = event.results[i];
    if (result === undefined || !result.isFinal) continue;
    const alternative = result[0];
    if (alternative !== undefined) parts.push(alternative.transcript);
  }
  return parts.join(" ").trim();
}

export function createVoiceRecognizer(
  ctor: SpeechRecognitionCtor,
  lang: string,
  handlers: VoiceHandlers,
): VoiceRecognizer {
  const recognition = new ctor();
  recognition.lang = lang;
  recognition.continuous = false;
  recognition.interimResults = false;
  recognition.maxAlternatives = 1;
  recognition.onresult = (event) => {
    const text = finalTranscript(event);
    if (text.length > 0) handlers.onTranscript(text);
  };
  recognition.onerror = (event) => {
    const failure = failureFor(event.error);
    if (failure !== null) handlers.onFailure(failure);
  };
  recognition.onend = () => handlers.onEnd();
  return {
    start() {
      try {
        recognition.start();
      } catch {
        handlers.onFailure("failed");
      }
    },
    stop() {
      recognition.stop();
    },
    abort() {
      recognition.abort();
    },
  };
}
