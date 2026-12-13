use eq_core::{
    audio::{
        catalogue::{AudioCatalogue, AudioRecording, VerseTiming, baked},
        offline::offline_allowed,
        policy::{
            AYAH_REPEAT, DEFAULT_PLAYBACK_RATE, DELAY_MS, MAX_LOAD_RETRIES, PLAYBACK_RATES,
            SET_REPEAT, nearest_rate, retry_delay_ms,
        },
        queue::{PlayQueue, QueueItem, QueueSegment, build_queue},
        repeat::{
            RepeatAction, RepeatPlan, RepeatPlanInput, RepeatPreset, RepeatRun, RepeatStep,
            add_preset, load_presets, new_preset_id, normalize_plan, plan_length, plan_steps,
            remove_preset, save_presets,
        },
        url::{AyahRef, is_allowed_audio_url, resolve_ayah_audio},
    },
    quran::meta::meta,
};
use nsh_core::{JsonValue, prelude::*};
use serde_json::json;

use super::common::BridgeKv;

thread_local! {
    static CATALOGUE: AudioCatalogue = baked();
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Segment {
    pub surah: u16,
    pub from: u16,
    pub to: u16,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct QueueEntry {
    pub surah: u16,
    pub ayah: u16,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Queue {
    pub segments: Vec<Segment>,
    pub items: Vec<QueueEntry>,
    pub index: u32,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ResolvedAudio {
    pub url: String,
    pub start_sec: f64,
    pub end_sec: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct RepeatInput {
    pub surah: u16,
    pub from: f64,
    pub to: f64,
    #[prop(default = 1.0)]
    pub ayah_repeat: f64,
    #[prop(default = 1.0)]
    pub set_repeat: f64,
    #[prop(default)]
    pub delay_ms: f64,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Plan {
    pub surah: u16,
    pub from: u16,
    pub to: u16,
    pub ayah_repeat: u32,
    pub set_repeat: u32,
    pub delay_ms: f64,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Step {
    pub surah: u16,
    pub ayah: u16,
    pub pass: u32,
    pub passes: u32,
    pub ayah_pass: u32,
    pub ayah_passes: u32,
    pub ordinal: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum RepeatActionKind {
    #[default]
    Play,
    Wait,
    Done,
    Cancelled,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct RepeatNext {
    pub action: RepeatActionKind,
    pub step: Option<Step>,
    pub wait_ms: Option<f64>,
}

fn to_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn queue_js(q: &PlayQueue) -> Queue {
    Queue {
        segments: q
            .segments
            .iter()
            .map(|s| Segment {
                surah: s.surah,
                from: s.from,
                to: s.to,
            })
            .collect(),
        items: q
            .items
            .iter()
            .map(|i| QueueEntry {
                surah: i.surah,
                ayah: i.ayah,
            })
            .collect(),
        index: to_u32(q.index),
    }
}

fn queue_of(q: &Queue) -> PlayQueue {
    PlayQueue {
        segments: q
            .segments
            .iter()
            .map(|s| QueueSegment {
                surah: s.surah,
                from: s.from,
                to: s.to,
            })
            .collect(),
        items: q
            .items
            .iter()
            .map(|i| QueueItem {
                surah: i.surah,
                ayah: i.ayah,
            })
            .collect(),
        index: q.index as usize,
    }
}

fn input_of(i: &RepeatInput) -> RepeatPlanInput {
    RepeatPlanInput {
        surah: i.surah,
        from: i.from,
        to: i.to,
        ayah_repeat: i.ayah_repeat,
        set_repeat: i.set_repeat,
        delay_ms: i.delay_ms,
    }
}

fn plan_js(p: &RepeatPlan) -> Plan {
    Plan {
        surah: p.surah,
        from: p.from,
        to: p.to,
        ayah_repeat: p.ayah_repeat,
        set_repeat: p.set_repeat,
        delay_ms: p.delay_ms as f64,
    }
}

fn plan_of(p: &Plan) -> RepeatPlan {
    RepeatPlan {
        surah: p.surah,
        from: p.from,
        to: p.to,
        ayah_repeat: p.ayah_repeat,
        set_repeat: p.set_repeat,
        delay_ms: p.delay_ms.max(0.0) as u64,
    }
}

fn step_js(s: &RepeatStep) -> Step {
    Step {
        surah: s.surah,
        ayah: s.ayah,
        pass: s.pass,
        passes: s.passes,
        ayah_pass: s.ayah_pass,
        ayah_passes: s.ayah_passes,
        ordinal: to_u32(s.ordinal),
        total: to_u32(s.total),
    }
}

fn recording_json(r: &AudioRecording) -> JsonValue {
    let timing = match &r.timing {
        VerseTiming::FilePerAyah => json!({ "kind": "filePerAyah" }),
        VerseTiming::SurahFile { ayah_start_ms } => {
            json!({ "kind": "surahFile", "ayahStartMs": ayah_start_ms })
        }
    };
    json!({
        "id": r.id,
        "reciterId": r.reciter_id,
        "label": r.label,
        "urlTemplate": r.url_template,
        "timing": timing,
        "offlineAllowed": offline_allowed(r),
        "licence": { "name": r.licence.name, "url": r.licence.url },
        "attribution": { "en": r.attribution.en, "ar": r.attribution.ar, "url": r.attribution.url },
    })
}

fn preset_json(p: &RepeatPreset) -> JsonValue {
    json!({
        "id": p.id,
        "name": p.name,
        "input": {
            "surah": p.input.surah,
            "from": p.input.from,
            "to": p.input.to,
            "ayahRepeat": p.input.ayah_repeat,
            "setRepeat": p.input.set_repeat,
            "delayMs": p.input.delay_ms,
        },
    })
}

fn presets_json(presets: &[RepeatPreset]) -> JsonValue {
    JsonValue::Array(presets.iter().map(preset_json).collect())
}

#[module]
pub struct EqAudio;

#[module]
impl EqAudio {
    pub const MAX_LOAD_RETRIES: f64 = MAX_LOAD_RETRIES as f64;
    pub const DEFAULT_PLAYBACK_RATE: f64 = DEFAULT_PLAYBACK_RATE as f64;

    pub fn enabled() -> bool {
        CATALOGUE.with(AudioCatalogue::enabled)
    }

    pub fn reciters() -> JsonValue {
        CATALOGUE.with(|c| {
            JsonValue::Array(
                c.reciters
                    .iter()
                    .map(|r| json!({ "id": r.id, "name": r.name }))
                    .collect(),
            )
        })
    }

    pub fn recordings() -> JsonValue {
        CATALOGUE.with(|c| JsonValue::Array(c.recordings.iter().map(recording_json).collect()))
    }

    pub fn recording(id: String) -> JsonValue {
        CATALOGUE.with(|c| {
            c.recording_by_id(&id)
                .map_or(JsonValue::Null, recording_json)
        })
    }

    pub fn default_recording_id() -> Option<String> {
        CATALOGUE.with(|c| c.default_recording_id().map(str::to_owned))
    }

    pub fn chapters() -> JsonValue {
        JsonValue::Array(
            meta()
                .surahs()
                .iter()
                .map(|s| {
                    json!({
                        "surah": s.num,
                        "name": s.name,
                        "arabic": s.arabic,
                        "ayahCount": s.ayah_count,
                    })
                })
                .collect(),
        )
    }

    pub fn resolve(recording_id: String, surah: u16, ayah: u16) -> Option<ResolvedAudio> {
        let count = meta().surah(surah).map(|s| s.ayah_count);
        CATALOGUE.with(|c| {
            let recording = c.recording_by_id(&recording_id)?;
            resolve_ayah_audio(recording, AyahRef { surah, ayah }, count).map(|r| ResolvedAudio {
                url: r.url,
                start_sec: r.start_sec,
                end_sec: r.end_sec,
            })
        })
    }

    pub fn is_allowed_url(url: String) -> bool {
        is_allowed_audio_url(&url)
    }

    pub fn playback_rates() -> Vec<f64> {
        PLAYBACK_RATES.iter().map(|r| f64::from(*r)).collect()
    }

    pub fn nearest_rate(value: f64) -> f64 {
        f64::from(nearest_rate(value))
    }

    pub fn retry_delay_ms(attempt: u32) -> Option<f64> {
        retry_delay_ms(attempt).map(|ms| ms as f64)
    }

    pub fn limits() -> JsonValue {
        json!({
            "ayahRepeat": { "min": AYAH_REPEAT.min, "max": AYAH_REPEAT.max },
            "setRepeat": { "min": SET_REPEAT.min, "max": SET_REPEAT.max },
            "delayMs": { "min": DELAY_MS.min, "max": DELAY_MS.max },
        })
    }

    pub fn build_queue(segments: Vec<Segment>) -> Option<Queue> {
        let segments: Vec<QueueSegment> = segments
            .iter()
            .map(|s| QueueSegment {
                surah: s.surah,
                from: s.from,
                to: s.to,
            })
            .collect();
        build_queue(&segments).as_ref().map(queue_js)
    }

    pub fn queue_at(queue: Queue, index: u32) -> Option<Queue> {
        queue_of(&queue).at(index as usize).as_ref().map(queue_js)
    }

    pub fn queue_step(queue: Queue, forward: bool) -> Option<Queue> {
        queue_of(&queue).step(forward).as_ref().map(queue_js)
    }

    pub fn queue_current(queue: Queue) -> Option<QueueEntry> {
        queue_of(&queue).current().map(|i| QueueEntry {
            surah: i.surah,
            ayah: i.ayah,
        })
    }

    pub fn surah_boundary(queue: Queue, forward: bool) -> Option<u32> {
        queue_of(&queue).surah_boundary(forward).map(to_u32)
    }

    pub fn normalize_plan(input: RepeatInput) -> Option<Plan> {
        let count = meta().surah(input.surah)?.ayah_count;
        normalize_plan(input_of(&input), count)
            .as_ref()
            .map(plan_js)
    }

    pub fn plan_length(plan: Plan) -> u32 {
        to_u32(plan_length(&plan_of(&plan)))
    }

    pub fn plan_steps(plan: Plan) -> Vec<Step> {
        plan_steps(&plan_of(&plan)).iter().map(step_js).collect()
    }

    pub fn presets() -> JsonValue {
        presets_json(&load_presets(&BridgeKv))
    }

    pub fn add_preset(name: String, input: RepeatInput) -> JsonValue {
        let preset = RepeatPreset {
            id: new_preset_id(),
            name,
            input: input_of(&input),
        };
        let next = add_preset(&load_presets(&BridgeKv), preset);
        save_presets(&BridgeKv, &next);
        presets_json(&next)
    }

    pub fn remove_preset(id: String) -> JsonValue {
        let next = remove_preset(&load_presets(&BridgeKv), &id);
        save_presets(&BridgeKv, &next);
        presets_json(&next)
    }
}

#[class]
pub struct EqRepeatRun {
    run: RepeatRun,
}

#[class]
impl EqRepeatRun {
    pub fn new(plan: Plan) -> Self {
        let plan = plan_of(&plan);
        Self {
            run: RepeatRun::new(plan_steps(&plan), plan.delay_ms),
        }
    }

    pub fn next(&mut self) -> RepeatNext {
        match self.run.next_action() {
            RepeatAction::Play(step) => RepeatNext {
                action: RepeatActionKind::Play,
                step: Some(step_js(&step)),
                wait_ms: None,
            },
            RepeatAction::Wait(ms) => RepeatNext {
                action: RepeatActionKind::Wait,
                step: None,
                wait_ms: Some(ms as f64),
            },
            RepeatAction::Done => RepeatNext {
                action: RepeatActionKind::Done,
                ..RepeatNext::default()
            },
            RepeatAction::Cancelled => RepeatNext {
                action: RepeatActionKind::Cancelled,
                ..RepeatNext::default()
            },
        }
    }

    pub fn cancel(&mut self) {
        self.run.cancel();
    }
}
