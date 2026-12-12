use std::collections::BTreeMap;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioLicence {
    pub name: String,
    pub url: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioAttribution {
    pub en: String,
    pub ar: String,
    pub url: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioReciter {
    pub id: String,
    pub name: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerseTiming {
    FilePerAyah,
    SurahFile { ayah_start_ms: BTreeMap<u16, u64> },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioRecording {
    pub id: String,
    pub reciter_id: String,
    pub label: String,
    pub url_template: String,
    pub timing: VerseTiming,
    pub offline_allowed: bool,
    pub licence: AudioLicence,
    pub attribution: AudioAttribution,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioCatalogue {
    pub reciters: Vec<AudioReciter>,
    pub recordings: Vec<AudioRecording>,
}
fn quran_foundation_licence() -> AudioLicence {
    AudioLicence {
        name: "Quran Foundation Developer Terms (streaming)".into(),
        url: "https://api-docs.quran.foundation/legal/developer-terms/".into(),
    }
}

fn quran_foundation_attribution() -> AudioAttribution {
    AudioAttribution {
        en: "Audio streamed via Quran Foundation (quran.foundation)".into(),
        ar: "الصوت يُبث عبر مؤسسة القرآن (quran.foundation)".into(),
        url: "https://quran.foundation".into(),
    }
}

fn streaming_only(id: &str, reciter_id: &str, label: &str, url_template: &str) -> AudioRecording {
    AudioRecording {
        id: id.into(),
        reciter_id: reciter_id.into(),
        label: label.into(),
        url_template: url_template.into(),
        timing: VerseTiming::FilePerAyah,
        // why: Quran Foundation Developer Terms allow in-app streaming with attribution, never offline redistribution.
        offline_allowed: false,
        licence: quran_foundation_licence(),
        attribution: quran_foundation_attribution(),
    }
}

pub fn baked() -> AudioCatalogue {
    AudioCatalogue {
        reciters: vec![
            AudioReciter {
                id: "alafasy".into(),
                name: "Mishary Rashid Alafasy".into(),
            },
            AudioReciter {
                id: "husary".into(),
                name: "Mahmoud Khalil Al-Husary".into(),
            },
        ],
        recordings: vec![
            streaming_only(
                "qf-alafasy",
                "alafasy",
                "Murattal, 128 kbps",
                "https://verses.quran.foundation/Alafasy/mp3/{surah}{ayah}.mp3",
            ),
            streaming_only(
                "qf-husary",
                "husary",
                "Murattal, 64 kbps",
                "https://mirrors.quranicaudio.com/everyayah/Husary_64kbps/{surah}{ayah}.mp3",
            ),
        ],
    }
}

impl AudioCatalogue {
    pub fn enabled(&self) -> bool {
        !self.recordings.is_empty()
    }
    pub fn default_recording_id(&self) -> Option<&str> {
        self.recordings.first().map(|r| r.id.as_str())
    }
    pub fn recording_by_id(&self, id: &str) -> Option<&AudioRecording> {
        self.recordings.iter().find(|r| r.id == id)
    }
    pub fn reciter_by_id(&self, id: &str) -> Option<&AudioReciter> {
        self.reciters.iter().find(|r| r.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::audio::url::{AyahRef, is_allowed_audio_url, resolve_ayah_audio};

    #[test]
    fn shipped_catalogue_streams_two_quran_foundation_recordings() {
        let c = baked();
        assert!(c.enabled());
        assert_eq!(c.default_recording_id(), Some("qf-alafasy"));
        assert_eq!(c.recordings.len(), 2);
        let first = AyahRef { surah: 1, ayah: 1 };
        let expected = [
            "https://verses.quran.foundation/Alafasy/mp3/001001.mp3",
            "https://mirrors.quranicaudio.com/everyayah/Husary_64kbps/001001.mp3",
        ];
        for (r, url) in c.recordings.iter().zip(expected) {
            assert!(!r.offline_allowed, "{} must stay streaming-only", r.id);
            assert_eq!(r.timing, VerseTiming::FilePerAyah);
            assert!(c.reciter_by_id(&r.reciter_id).is_some());
            let got = resolve_ayah_audio(r, first, Some(7)).unwrap();
            assert_eq!(got.url, url);
            assert!(is_allowed_audio_url(&got.url));
            assert!(r.licence.url.starts_with("https://"));
            assert!(r.attribution.url.starts_with("https://"));
        }
    }
}
