use std::collections::BTreeMap;

use serde_json::{Map, Value};

use super::catalogue::AudioRecording;
use super::policy::{OFFLINE_AUDIO_MAX_FILE_BYTES, admit_offline_bytes};
use crate::kv::KeyValue;

pub const OFFLINE_AUDIO_INDEX_KEY: &str = "easyquran.audio.offlineIndex.v1";
pub const OFFLINE_AUDIO_DIR: &str = "audio";

pub type OfflineIndex = BTreeMap<String, u64>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheResult {
    Ok,
    Limit,
    Failed,
}

pub fn parse_index(raw: &str) -> OfflineIndex {
    let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(raw) else {
        return OfflineIndex::new();
    };
    obj.into_iter()
        .filter_map(|(url, bytes)| {
            let n = bytes.as_f64()?;
            let ok = n.is_finite() && n >= 1.0 && n <= OFFLINE_AUDIO_MAX_FILE_BYTES as f64;
            ok.then_some((url, n as u64))
        })
        .collect()
}

pub fn encode_index(index: &OfflineIndex) -> String {
    let obj: Map<String, Value> = index
        .iter()
        .map(|(url, bytes)| (url.clone(), Value::from(*bytes)))
        .collect();
    Value::Object(obj).to_string()
}

pub fn read_index(kv: &dyn KeyValue) -> OfflineIndex {
    kv.get(OFFLINE_AUDIO_INDEX_KEY)
        .map(|raw| parse_index(&raw))
        .unwrap_or_default()
}

pub fn write_index(kv: &dyn KeyValue, index: &OfflineIndex) -> bool {
    kv.set(OFFLINE_AUDIO_INDEX_KEY, &encode_index(index))
        .is_ok()
}

pub fn bytes_used(index: &OfflineIndex) -> u64 {
    index.values().sum()
}

pub fn offline_allowed(recording: &AudioRecording) -> bool {
    recording.offline_allowed
}

pub fn admit_recording(recording: &AudioRecording) -> CacheResult {
    if offline_allowed(recording) {
        return CacheResult::Ok;
    }
    CacheResult::Failed
}

pub fn admit(index: &OfflineIndex, bytes: u64) -> CacheResult {
    if admit_offline_bytes(bytes_used(index), bytes) {
        return CacheResult::Ok;
    }
    CacheResult::Limit
}

pub fn offline_file_name(url: &str) -> String {
    let mut out = String::with_capacity(url.len() + 8);
    for b in url.bytes() {
        if b.is_ascii_alphanumeric() || b == b'.' || b == b'-' {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("_{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kv::MemoryKv;

    #[test]
    fn index_round_trips_and_filters() {
        let kv = MemoryKv::default();
        let mut index = OfflineIndex::new();
        index.insert("https://a/1.mp3".into(), 10);
        assert!(write_index(&kv, &index));
        assert_eq!(read_index(&kv), index);
        let bad = parse_index(r#"{"a":0,"b":99999999999,"c":"x","d":5}"#);
        assert_eq!(bad.into_iter().collect::<Vec<_>>(), [("d".to_owned(), 5)]);
    }

    #[test]
    fn budget() {
        let mut index = OfflineIndex::new();
        index.insert("a".into(), OFFLINE_AUDIO_MAX_FILE_BYTES);
        assert_eq!(admit(&index, 1), CacheResult::Ok);
        assert_eq!(
            admit(&index, OFFLINE_AUDIO_MAX_FILE_BYTES + 1),
            CacheResult::Limit
        );
    }

    #[test]
    fn streaming_only_recordings_are_never_cached() {
        for r in &crate::audio::catalogue::baked().recordings {
            assert!(!offline_allowed(r));
            assert_eq!(admit_recording(r), CacheResult::Failed);
        }
    }

    #[test]
    fn file_names_are_flat_and_distinct() {
        let a = offline_file_name("https://h.org/001/001001.mp3");
        assert!(!a.contains('/') && !a.contains(':'));
        assert_ne!(offline_file_name("a/b"), offline_file_name("a_2Fb"));
        assert!(a.ends_with(".mp3"));
    }
}
