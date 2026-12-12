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

use super::{
    groups,
    kit::{self, control_row, group, group_header},
    pill, section_frame,
};
use crate::{
    features::downloads::rows::{caption, row_frame, row_label},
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
        popups::{Action, action_menu},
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
        ArabicFont::DigitalKhattIndopak => keys::SETTINGS_READING_FONT_DIGITALKHATT_INDOPAK,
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
    // A Mac row and a phone's two-value segmented control: label leading,
    // the control trailing.
    if inline_rows() {
        return row_frame()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                view()
                    .flex_1()
                    .min_w_0()
                    .flex_col()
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
    (shrink_name, grow_name): (Key, Key),
    value: impl Fn() -> f32 + Copy + 'static,
    can_shrink: impl Fn() -> bool + 'static,
    can_grow: impl Fn() -> bool + 'static,
    shrink: impl Fn() + 'static,
    grow: impl Fn() + 'static,
) -> AnyElement {
    let control = kit::stepper(
        kit::StepperNames {
            name: tr(title),
            shrink: tr(shrink_name),
            grow: tr(grow_name),
        },
        move || SharedString::from(format!("{}px", value())),
        can_shrink,
        can_grow,
        shrink,
        grow,
    );
    if inline_rows() {
        return control_row(t(title), None, control);
    }
    row_frame()
        .child(row_label(t(title)))
        .child(view().flex_row().child(control))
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
    let control = if inline_rows() {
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
    };
    control_row(
        t(keys::SETTINGS_READING_RESUME),
        Some(caption(t(keys::SETTINGS_READING_RESUME_NOTE))),
        control,
    )
}

/// Phones: a longer list (scripts, fonts) as one row whose trailing
/// button names the current choice and opens the system's menu of them
/// (UIMenu on iOS, the list dialog on Android).
fn menu_row(
    title: Key,
    current: impl Fn() -> SharedString + 'static,
    actions: impl Fn() -> Vec<Action> + 'static,
) -> AnyElement {
    control_row(t(title), None, action_menu(current, actions))
}

fn script_menu(reader: ReaderStore, env: eq_core::quran::read::DataEnvironment) -> AnyElement {
    menu_row(
        keys::SETTINGS_READING_SCRIPT,
        move || SharedString::from(tr(script_key(reader.script()))),
        move || {
            ArabicSource::ALL
                .into_iter()
                .filter(|s| is_script_enabled(*s, env))
                .map(|s| {
                    Action::new(tr(script_key(s)), move || reader.set_script(s))
                        .checked(reader.script() == s)
                })
                .collect()
        },
    )
}

fn font_menu(reader: ReaderStore) -> AnyElement {
    menu_row(
        keys::SETTINGS_READING_ARABIC_FONT,
        move || SharedString::from(tr(font_key(reader.arabic_font()))),
        move || {
            ArabicFont::ALL
                .into_iter()
                .map(|f| {
                    Action::new(tr(font_key(f)), move || reader.set_arabic_font(f))
                        .checked(reader.arabic_font() == f)
                })
                .collect()
        },
    )
}

pub fn section() -> AnyElement {
    let reader = ReaderStore::get();
    let env = data_environment();
    // The gated scripts are simply not offered: no note about the gate
    // (release builds would show a developer's note to every reader, and
    // development builds gate nothing).
    let phone = !is_desktop();
    let (modes, scripts, fonts, families) = controls_for_platform(reader, env);
    let arabic_size = stepper(
        keys::READER_ARABIC_TEXT_SIZE,
        (
            keys::READER_SMALLER_ARABIC_TEXT,
            keys::READER_LARGER_ARABIC_TEXT,
        ),
        move || reader.font_size(),
        move || reader.can_shrink(),
        move || reader.can_grow(),
        move || reader.smaller(),
        move || reader.bigger(),
    );
    let translation_size = stepper(
        keys::SETTINGS_READING_TRANSLATION_SIZE,
        (
            keys::NATIVE_READER_SMALLER_TRANSLATION,
            keys::NATIVE_READER_LARGER_TRANSLATION,
        ),
        move || reader.translation_size(),
        move || reader.translation_size() > TRANSLATION_FONT_MIN,
        move || reader.translation_size() < TRANSLATION_FONT_MAX,
        move || reader.shrink_translation(),
        move || reader.grow_translation(),
    );
    let (script_row, font_row) = if phone {
        (script_menu(reader, env), font_menu(reader))
    } else {
        (
            choices(keys::SETTINGS_READING_SCRIPT, scripts, None),
            choices(keys::SETTINGS_READING_ARABIC_FONT, fonts, None),
        )
    };
    section_frame(
        SettingsSection::Reading,
        keys::SETTINGS_READING_INTRO,
        groups(vec![
            group(
                None,
                vec![choices(keys::READER_MODE, modes, None), resume_row()],
                None,
            ),
            group(
                Some(group_header(t(keys::READER_READING_ARABIC))),
                vec![script_row, font_row, arabic_size],
                None,
            ),
            group(
                Some(group_header(t(keys::READER_READING_TRANSLATION))),
                vec![
                    choices(keys::SETTINGS_READING_TRANSLATION_FONT, families, None),
                    translation_size,
                ],
                None,
            ),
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
/// controls (UIKit's on iOS, Material's on Android); the other desktops
/// keep the web's pills ([`pill_controls`]).
fn controls_for_platform(
    reader: ReaderStore,
    env: eq_core::quran::read::DataEnvironment,
) -> Controls {
    if mac_rows() {
        return mac_controls(reader, env);
    }
    if is_desktop() {
        return pill_controls(reader, env);
    }
    // Phones: scripts and fonts are menu rows ([`script_menu`],
    // [`font_menu`]), built by the section itself.
    (
        vec![mode_control(reader)],
        Vec::new(),
        Vec::new(),
        vec![family_control(reader)],
    )
}

/// The web's pills for every reading choice (the desktops other than the
/// Mac).
fn pill_controls(reader: ReaderStore, env: eq_core::quran::read::DataEnvironment) -> Controls {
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
    (modes, scripts, fonts, families)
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
