//! Reading (PARITY J3; web `ReadingSection.svelte`): mode, Arabic script
//! (production gates IndoPak and Tajweed), Arabic font, Arabic size,
//! translation font and size, instant resume. UI over `ReaderStore` (and
//! `AppearanceStore` for instant resume, which the web keeps in prefs).
//!
//! Not here: the web's live preview, which sets fixed specimen verses;
//! Quran text on native only comes from the databases.

use eq_core::{
    i18n::{Key, keys},
    quran::{read::is_script_enabled, types::ArabicSource},
    routes::ReaderMode,
};
use nsh_core::{element::AnyElement, prelude::*};

use super::{pill, section_frame};
use crate::{
    features::downloads::rows::{caption, list_card, row_frame, row_label},
    shell::routes::SettingsSection,
    stores::{
        appearance::AppearanceStore,
        locale::{t, tr},
        reader::{
            ReaderStore, TRANSLATION_FONT_MAX, TRANSLATION_FONT_MIN, TranslationFamily,
            data_environment,
        },
    },
    ui::{
        arabic::ArabicFont,
        button::{ButtonSize, ButtonVariant, button_with},
        text::{TextRole, role},
        tokens,
    },
};

fn script_key(source: ArabicSource) -> Key {
    match source {
        ArabicSource::Uthmani => keys::SETTINGS_READING_SCRIPT_UTHMANI,
        ArabicSource::AnnotatedUthmani => keys::SETTINGS_READING_SCRIPT_UTHMANI_ANNOTATED,
        ArabicSource::SimpleClean => keys::SETTINGS_READING_SCRIPT_SIMPLE_CLEAN,
        ArabicSource::IndoPak => keys::SETTINGS_READING_SCRIPT_INDOPAK,
        ArabicSource::Tajweed => keys::SETTINGS_READING_SCRIPT_TAJWEED,
    }
}

fn font_key(font: ArabicFont) -> Key {
    match font {
        ArabicFont::Amiri => keys::SETTINGS_READING_FONT_AMIRI,
        ArabicFont::ScheherazadeNew => keys::SETTINGS_READING_FONT_SCHEHERAZADE,
        ArabicFont::NotoNaskhArabic => keys::SETTINGS_READING_FONT_NOTO,
        ArabicFont::KfgqpcHafs => keys::SETTINGS_READING_FONT_HAFS,
        ArabicFont::KfgqpcTahaV1 => keys::SETTINGS_READING_FONT_TAHA_V1,
        ArabicFont::KfgqpcTahaV1Bold => keys::SETTINGS_READING_FONT_TAHA_V1_BOLD,
    }
}

fn family_key(family: TranslationFamily) -> Key {
    match family {
        TranslationFamily::Sans => keys::SETTINGS_READING_FONT_SANS,
        TranslationFamily::Serif => keys::SETTINGS_READING_FONT_SERIF,
    }
}

/// A Mac settings row: label (and note) leading, the control trailing,
/// as System Settings lays them out; elsewhere the label over the control.
fn mac_rows() -> bool {
    crate::ui::native_kit::on_macos() && is_desktop()
}

/// A phone settings row with one small control (a switch, a stepper):
/// label leading, the control trailing, as iOS and Android settings lists
/// lay them out. A row of choices keeps the label over its control.
fn inline_rows() -> bool {
    mac_rows() || !is_desktop()
}

fn choices(title: Key, items: Vec<AnyElement>, note: Option<AnyElement>) -> AnyElement {
    if mac_rows() {
        return row_frame()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                view()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(row_label(t(title)))
                    .children(note),
            )
            .child(view().flex_row().items_center().gap_2().children(items))
            .into_element();
    }
    row_frame()
        .child(row_label(t(title)))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_1p5()
                .max_w(px(448.0))
                .children(items),
        )
        .children(note)
        .into_element()
}

fn stepper(
    title: Key,
    value: impl Fn() -> f32 + Copy + 'static,
    can_shrink: impl Fn() -> bool + 'static,
    can_grow: impl Fn() -> bool + 'static,
    shrink: impl Fn() + 'static,
    grow: impl Fn() + 'static,
) -> AnyElement {
    let inline = inline_rows();
    row_frame()
        .when(inline, |r| {
            r.flex_row().items_center().justify_between().gap_4()
        })
        .child(row_label(t(title)))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2p5()
                .label(tr(title))
                .child(button_with(
                    "−",
                    ButtonVariant::Outline,
                    ButtonSize::Small,
                    move || !can_shrink(),
                    Some(tr(title)),
                    shrink,
                ))
                .child(
                    role(
                        move || SharedString::from(format!("{}px", value())),
                        TextRole::Caption,
                    )
                    .tabular_nums()
                    .min_w(px(48.0))
                    .text_center()
                    .text_color(tokens::foreground_secondary),
                )
                .child(button_with(
                    "+",
                    ButtonVariant::Outline,
                    ButtonSize::Small,
                    move || !can_grow(),
                    Some(tr(title)),
                    grow,
                )),
        )
        .into_element()
}

fn resume_row() -> AnyElement {
    let prefs = AppearanceStore::get();
    let label = move || {
        let key = if prefs.instant_resume() {
            keys::READER_ON
        } else {
            keys::READER_OFF
        };
        SharedString::from(tr(key))
    };
    row_frame()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_4()
        .child(
            view()
                .flex_1()
                .min_w_0()
                .flex_col()
                .gap_0p5()
                .child(row_label(t(keys::SETTINGS_READING_RESUME)))
                .child(caption(t(keys::SETTINGS_READING_RESUME_NOTE))),
        )
        .child(if inline_rows() {
            crate::ui::native::switch_control(
                tr(keys::SETTINGS_READING_RESUME),
                move || prefs.instant_resume(),
                move |on| prefs.set_instant_resume(on),
            )
        } else {
            pill(
                label,
                tr(keys::SETTINGS_READING_RESUME),
                move || prefs.instant_resume(),
                move || prefs.set_instant_resume(!prefs.instant_resume()),
            )
        })
        .into_element()
}

pub fn section() -> AnyElement {
    let reader = ReaderStore::get();
    let env = data_environment();
    let modes = [
        (ReaderMode::Verse, keys::READER_AYAH_BY_AYAH),
        (ReaderMode::Reading, keys::READER_READING),
    ]
    .into_iter()
    .map(|(m, key)| {
        pill(
            t(key),
            tr(key),
            move || reader.mode() == m,
            move || reader.set_mode(m),
        )
    })
    .collect();
    let scripts = ArabicSource::ALL
        .into_iter()
        .map(|s| {
            crate::ui::button::choice_button(
                t(script_key(s)),
                tr(script_key(s)),
                move || reader.script() == s,
                !is_script_enabled(s, env),
                move || reader.set_script(s),
            )
            .into_element()
        })
        .collect();
    let disabled_note = ArabicSource::ALL
        .into_iter()
        .any(|s| !is_script_enabled(s, env))
        .then(|| caption(t(keys::SETTINGS_READING_SCRIPT_DISABLED_NOTE)).into_element());
    let fonts = ArabicFont::ALL
        .into_iter()
        .map(|f| {
            pill(
                t(font_key(f)),
                tr(font_key(f)),
                move || reader.arabic_font() == f,
                move || reader.set_arabic_font(f),
            )
        })
        .collect();
    let families = [TranslationFamily::Sans, TranslationFamily::Serif]
        .into_iter()
        .map(|f| {
            pill(
                t(family_key(f)),
                tr(family_key(f)),
                move || reader.translation_family() == f,
                move || reader.set_translation_family(f),
            )
        })
        .collect();
    let (modes, scripts, fonts, families) =
        controls_for_platform(reader, env, (modes, scripts, fonts, families));
    section_frame(
        SettingsSection::Reading,
        keys::SETTINGS_READING_INTRO,
        list_card(vec![
            choices(keys::READER_MODE, modes, None),
            choices(keys::SETTINGS_READING_SCRIPT, scripts, disabled_note),
            choices(keys::SETTINGS_READING_ARABIC_FONT, fonts, None),
            stepper(
                keys::READER_ARABIC_TEXT_SIZE,
                move || reader.font_size(),
                move || reader.can_shrink(),
                move || reader.can_grow(),
                move || reader.smaller(),
                move || reader.bigger(),
            ),
            choices(keys::SETTINGS_READING_TRANSLATION_FONT, families, None),
            stepper(
                keys::SETTINGS_READING_TRANSLATION_SIZE,
                move || reader.translation_size(),
                move || reader.translation_size() > TRANSLATION_FONT_MIN,
                move || reader.translation_size() < TRANSLATION_FONT_MAX,
                move || reader.shrink_translation(),
                move || reader.grow_translation(),
            ),
            resume_row(),
        ]),
    )
}

type Controls = (
    Vec<AnyElement>,
    Vec<AnyElement>,
    Vec<AnyElement>,
    Vec<AnyElement>,
);

/// The reading choices' controls for this platform: the Mac's (see
/// [`mac_controls`]); on phones the two-value choices become segmented
/// controls (UIKit's on iOS, Material's on Android) while the longer lists
/// keep their pills; the other desktops keep `pills`.
fn controls_for_platform(
    reader: ReaderStore,
    env: eq_core::quran::read::DataEnvironment,
    pills: Controls,
) -> Controls {
    if mac_rows() {
        return mac_controls(reader, env);
    }
    if is_desktop() {
        return pills;
    }
    let (_, scripts, fonts, _) = pills;
    (
        vec![mode_control(reader)],
        scripts,
        fonts,
        vec![family_control(reader)],
    )
}

/// The Mac's controls for the reading choices: segmented for two values,
/// pop-up buttons for the longer lists (unavailable scripts greyed).
fn mac_controls(reader: ReaderStore, env: eq_core::quran::read::DataEnvironment) -> Controls {
    use crate::ui::native_kit::popup_choice;
    let mode = mode_control(reader);
    let script = popup_choice(
        ArabicSource::ALL
            .into_iter()
            .map(|s| {
                (
                    SharedString::from(tr(script_key(s))),
                    is_script_enabled(s, env),
                )
            })
            .collect(),
        move || {
            ArabicSource::ALL
                .iter()
                .position(|s| *s == reader.script())
                .unwrap_or(0)
        },
        move |at| {
            if let Some(s) = ArabicSource::ALL.get(at) {
                reader.set_script(*s);
            }
        },
        || view().into_element(),
    );
    let font = popup_choice(
        ArabicFont::ALL
            .into_iter()
            .map(|f| (SharedString::from(tr(font_key(f))), true))
            .collect(),
        move || {
            ArabicFont::ALL
                .iter()
                .position(|f| *f == reader.arabic_font())
                .unwrap_or(0)
        },
        move |at| {
            if let Some(f) = ArabicFont::ALL.get(at) {
                reader.set_arabic_font(*f);
            }
        },
        || view().into_element(),
    );
    let family = family_control(reader);
    (vec![mode], vec![script], vec![font], vec![family])
}

/// Verse or reading mode, as a segmented control.
fn mode_control(reader: ReaderStore) -> AnyElement {
    crate::ui::native::segmented(
        vec![
            (
                SharedString::from(tr(keys::READER_AYAH_BY_AYAH)),
                tr(keys::READER_AYAH_BY_AYAH),
            ),
            (
                SharedString::from(tr(keys::READER_READING)),
                tr(keys::READER_READING),
            ),
        ],
        tr(keys::READER_MODE),
        move || usize::from(reader.mode() == ReaderMode::Reading),
        move |at| {
            reader.set_mode(if at == 1 {
                ReaderMode::Reading
            } else {
                ReaderMode::Verse
            });
        },
    )
}

/// The translation's font family, as a segmented control.
fn family_control(reader: ReaderStore) -> AnyElement {
    crate::ui::native::segmented(
        vec![
            (
                SharedString::from(tr(family_key(TranslationFamily::Sans))),
                tr(family_key(TranslationFamily::Sans)),
            ),
            (
                SharedString::from(tr(family_key(TranslationFamily::Serif))),
                tr(family_key(TranslationFamily::Serif)),
            ),
        ],
        tr(keys::SETTINGS_READING_TRANSLATION_FONT),
        move || usize::from(reader.translation_family() == TranslationFamily::Serif),
        move |at| {
            reader.set_translation_family(if at == 1 {
                TranslationFamily::Serif
            } else {
                TranslationFamily::Sans
            });
        },
    )
}
