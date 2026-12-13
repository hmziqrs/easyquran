use std::path::PathBuf;

use eq_core::{
    quran::{
        meta::meta,
        types::ArabicSource,
        view::{tajweed::strip_tajweed_markup, text_marks::strip_transliteration_markup},
    },
    routes::{HOSTS, surah_ayah_path_for, surah_path_for},
    share::{CardInput, CardVerse, render_verse_card},
};
use nsh_core::prelude::*;

use super::{common::off_thread, routes::context};

const HAFS_FONT: &[u8] = include_bytes!("../../../../assets/fonts/uthmanic-hafs-v22.ttf");
const INDOPAK_FONT: &[u8] = include_bytes!("../../../../assets/fonts/indopak-reader-compat-v4.ttf");
const LATIN_FONT: &[u8] = include_bytes!("../../../../assets/fonts/Onest.ttf");
const SHARE_SPAN_MAX: i64 = 50;

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct CardVerseInput {
    pub text: String,
    pub reference: String,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct VerseCardInput {
    pub verses: Vec<CardVerseInput>,
    #[prop(default)]
    pub include_reference: bool,
    pub link: Option<String>,
    pub brand: String,
    pub footer: String,
    pub script: Option<String>,
}

fn arabic_font(script: Option<&str>) -> &'static [u8] {
    if script.and_then(ArabicSource::from_id) == Some(ArabicSource::IndoPak) {
        return INDOPAK_FONT;
    }
    HAFS_FONT
}

fn origin() -> String {
    format!("https://{}", HOSTS[0])
}

fn surah_name(surah: u16) -> String {
    meta()
        .surah(surah)
        .map_or_else(|| format!("Surah {surah}"), |s| s.name.clone())
}

fn surah_slug(surah: u16) -> String {
    meta()
        .surah(surah)
        .map_or_else(|| format!("surah-{surah}"), |s| s.slug.clone())
}

fn plain_text(text: &str) -> String {
    strip_tajweed_markup(&strip_transliteration_markup(text))
}

fn verse_ref_of(surah: u16, ayah: u16) -> String {
    format!("{} {surah}:{ayah}", surah_name(surah))
}

fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(
            |c| match c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                true => c,
                false => '-',
            },
        )
        .collect();
    match cleaned.ends_with(".png") {
        true => cleaned,
        false => format!("{cleaned}.png"),
    }
}

fn card_dir() -> PathBuf {
    nsh_core::data_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("share")
}

#[module]
pub struct EqShare;

#[module]
impl EqShare {
    pub const SPAN_MAX: f64 = 50.0;

    pub async fn verse_card(input: VerseCardInput) -> Result<Vec<u8>, String> {
        let font = arabic_font(input.script.as_deref());
        let card = CardInput {
            verses: input
                .verses
                .into_iter()
                .map(|v| CardVerse {
                    text: v.text,
                    reference: v.reference,
                })
                .collect(),
            include_reference: input.include_reference,
            link: input.link,
            brand: input.brand,
            footer: input.footer,
        };
        off_thread(move || render_verse_card(&card, font, LATIN_FONT))
            .await?
            .map_err(|e| format!("{e:?}"))
    }

    pub async fn save_card(bytes: Vec<u8>, file_name: String) -> Result<String, String> {
        let path = card_dir().join(safe_file_name(&file_name));
        let target = path.clone();
        off_thread(move || {
            if let Some(dir) = target.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(&target, bytes)
        })
        .await?
        .map_err(|e| e.to_string())?;
        Ok(path.to_string_lossy().into_owned())
    }

    pub fn verse_ref(surah: u16, ayah: u16) -> String {
        verse_ref_of(surah, ayah)
    }

    pub fn verse_link(surah: u16, ayah: u16, source_id: Option<String>) -> String {
        let ctx = context(source_id.as_deref());
        format!(
            "{}{}",
            origin(),
            surah_ayah_path_for(ctx.as_ref(), &surah_slug(surah), surah, ayah)
        )
    }

    pub fn range_link(surah: u16, from: u16, to: u16, source_id: Option<String>) -> String {
        let ctx = context(source_id.as_deref());
        format!(
            "{}{}?ayah={surah}:{from}-{surah}:{to}",
            origin(),
            surah_path_for(ctx.as_ref(), &surah_slug(surah))
        )
    }

    pub fn plain(text: String) -> String {
        plain_text(&text)
    }

    pub fn verse_share_text(text: String, surah: u16, ayah: u16, link: String) -> String {
        format!(
            "{}\n{}\n{link}",
            plain_text(&text),
            verse_ref_of(surah, ayah)
        )
    }

    pub fn range_share_text(
        surah: u16,
        ayahs: Vec<u16>,
        texts: Vec<String>,
        link: String,
        include_reference: bool,
        include_link: bool,
    ) -> String {
        let body: Vec<String> = ayahs
            .iter()
            .zip(texts.iter())
            .map(|(ayah, text)| {
                let text = plain_text(text);
                if include_reference {
                    return format!("{text}\n{}", verse_ref_of(surah, *ayah));
                }
                text
            })
            .collect();
        let mut parts = vec![body.join("\n\n")];
        if include_link {
            parts.push(link);
        }
        parts.join("\n\n")
    }

    pub fn range_title(surah: u16, from: u16, to: u16) -> String {
        format!("{} {surah}:{from}\u{2013}{to}", surah_name(surah))
    }

    pub fn range_problem(from: Option<f64>, to: Option<f64>, ayah_count: u16) -> Option<String> {
        let (Some(from), Some(to)) = (from, to) else {
            return Some("invalid".to_owned());
        };
        let (from, to) = (from as i64, to as i64);
        if from < 1 || to > i64::from(ayah_count) || from > to {
            return Some("invalid".to_owned());
        }
        if to - from + 1 > SHARE_SPAN_MAX {
            return Some("tooLong".to_owned());
        }
        None
    }
}
