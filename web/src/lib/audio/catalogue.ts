export interface AudioLicence {
  readonly name: string;
  readonly url: `https://${string}`;
}

export interface AudioAttribution {
  readonly en: string;
  readonly ar: string;
  readonly url: `https://${string}`;
}

export interface AudioReciter {
  readonly id: string;
  readonly name: string;
}

type Milliseconds = number;

export type VerseTiming =
  | { readonly kind: "file-per-ayah" }
  | {
      readonly kind: "surah-file";
      readonly ayahStartMs: Readonly<Record<number, Milliseconds>>;
    };

export interface AudioRecording {
  readonly id: string;
  readonly reciterId: string;
  readonly label: string;
  readonly urlTemplate: `https://${string}`;
  readonly timing: VerseTiming;
  readonly offlineAllowed: boolean;
  readonly licence: AudioLicence;
  readonly attribution: AudioAttribution;
}

export interface AudioCatalogue {
  readonly reciters: readonly AudioReciter[];
  readonly recordings: readonly AudioRecording[];
}

const QURAN_FOUNDATION_LICENCE: AudioLicence = {
  name: "Quran Foundation Developer Terms (streaming)",
  url: "https://api-docs.quran.foundation/legal/developer-terms/",
};

const QURAN_FOUNDATION_ATTRIBUTION: AudioAttribution = {
  en: "Audio streamed via Quran Foundation (quran.foundation)",
  ar: "الصوت يُبث عبر مؤسسة القرآن (quran.foundation)",
  url: "https://quran.foundation",
};

export const AUDIO_CATALOGUE: AudioCatalogue = {
  reciters: [
    { id: "alafasy", name: "Mishary Rashid Alafasy" },
    { id: "husary", name: "Mahmoud Khalil Al-Husary" },
  ],
  recordings: [
    {
      id: "qf-alafasy",
      reciterId: "alafasy",
      label: "Murattal, 128 kbps",
      urlTemplate: "https://verses.quran.foundation/Alafasy/mp3/{surah}{ayah}.mp3",
      timing: { kind: "file-per-ayah" },
      // why: Quran Foundation Developer Terms allow in-app streaming with attribution, never offline redistribution.
      offlineAllowed: false,
      licence: QURAN_FOUNDATION_LICENCE,
      attribution: QURAN_FOUNDATION_ATTRIBUTION,
    },
    {
      id: "qf-husary",
      reciterId: "husary",
      label: "Murattal, 64 kbps",
      urlTemplate: "https://mirrors.quranicaudio.com/everyayah/Husary_64kbps/{surah}{ayah}.mp3",
      timing: { kind: "file-per-ayah" },
      offlineAllowed: false,
      licence: QURAN_FOUNDATION_LICENCE,
      attribution: QURAN_FOUNDATION_ATTRIBUTION,
    },
  ],
};

export const AUDIO_ENABLED: boolean = AUDIO_CATALOGUE.recordings.length > 0;

export function defaultRecordingId(): string | undefined {
  return AUDIO_CATALOGUE.recordings[0]?.id;
}

export function recordingById(id: string): AudioRecording | undefined {
  return AUDIO_CATALOGUE.recordings.find((recording) => recording.id === id);
}

export function reciterById(id: string): AudioReciter | undefined {
  return AUDIO_CATALOGUE.reciters.find((reciter) => reciter.id === id);
}
