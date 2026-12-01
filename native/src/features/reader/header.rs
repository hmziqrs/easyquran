//! The reader's bar (web `ReaderShell.svelte`'s sticky header): the
//! translations trigger, live position (`PositionIndicator`), and the
//! reader settings sheet (the Ayah-by-Ayah / Reading toggle
//! `ReaderModeToggle`, script, face, A−/A+: the web's settings "Reading"
//! section, reachable from the reader on native).
//!
//! Phones: one navigation bar (back, the surah, trailing buttons) and a
//! small position line under it ([`phone_bar`]). Desktops: the window's
//! toolbar ([`reader_tools`]).

use eq_core::{
    i18n::keys,
    quran::{read::is_script_enabled, types::ArabicSource},
    routes::ReaderMode,
};
use nsh_core::element::AnyElement;
use nsh_core::prelude::*;

use super::model::position_of;
use crate::{
    stores::{
        locale::{t, t_args, tr},
        reader::{ReaderStore, data_environment},
    },
    ui::{
        arabic::ArabicFont,
        button::{ButtonSize, ButtonVariant, button_with, choice_button, icon_button},
        layout::divider,
        motion,
        sheet::sheet_of,
        text::section_title,
        tokens,
    },
};

/// "Page 2 · Juz 1 · Hizb 1" for the topmost verse (`positionLabel`).
fn position_text(top: Signal<Option<(u16, u16)>>) -> impl Fn() -> SharedString + 'static {
    let page = t_args(keys::READER_POSITION_PAGE, move || {
        let p = top.get().and_then(|(s, a)| position_of(s, a));
        vec![("page", i64::from(p.map_or(1, |p| p.global_page)).into())]
    });
    let juz = t_args(keys::READER_POSITION_JUZ, move || {
        let p = top.get().and_then(|(s, a)| position_of(s, a));
        vec![("juz", i64::from(p.map_or(1, |p| p.juz)).into())]
    });
    let hizb = t_args(keys::READER_POSITION_HIZB, move || {
        let p = top.get().and_then(|(s, a)| position_of(s, a));
        vec![("hizb", i64::from(p.map_or(1, |p| p.hizb)).into())]
    });
    move || {
        if top.get().is_none() {
            return SharedString::default();
        }
        format!("{} · {} · {}", page(), juz(), hizb()).into()
    }
}

/// The mode switch; `change` keeps the reading position across the reflow.
fn mode_toggle(
    prefs: ReaderStore,
    change: impl Fn(ReaderMode) + Copy + 'static,
) -> impl IntoElement {
    // Made again on a locale switch: the segments' names are fixed when made.
    dynamic(move || {
        let _ = locale();
        crate::ui::native::segmented(
            vec![
                (
                    SharedString::from(tr(keys::READER_AYAHS)),
                    tr(keys::READER_AYAH_BY_AYAH),
                ),
                (
                    SharedString::from(tr(keys::READER_READING)),
                    tr(keys::READER_READING),
                ),
            ],
            tr(keys::READER_READING_MODE),
            move || usize::from(prefs.mode() == ReaderMode::Reading),
            move |at| {
                change(if at == 1 {
                    ReaderMode::Reading
                } else {
                    ReaderMode::Verse
                });
            },
        )
    })
}

/// A phone's line under the navigation bar: where the reader is, as the
/// bar's subtitle, small and centred. Android's bar has no slot for page
/// buttons, so there the line also carries the translations and settings
/// icons; on iOS they are the navigation bar's own buttons.
pub fn phone_bar(
    top: Signal<Option<(u16, u16)>>,
    settings_open: Signal<bool>,
    translations: Option<AnyElement>,
) -> impl IntoElement {
    let buttons = !ios_phone();
    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap_1()
        .px_4()
        .min_h(px(if buttons { 40.0 } else { 20.0 }))
        .child(
            text(position_text(top))
                .flex_1()
                .min_w(px(0.0))
                .number_of_lines(1)
                .when(!buttons, |t| t.text_center())
                .text_xs()
                .tabular_nums()
                .text_color(tokens::muted_text),
        )
        .child(translations)
        .child(buttons.then(|| {
            icon_button("Aa", tr(keys::READER_SETTINGS), move || {
                settings_open.set(true);
            })
        }))
}

/// The reader's controls in the window's toolbar, after the title (the
/// desktops): the translations button, where the reader is, play and the
/// settings. The mode and the Arabic size live in the settings
/// inspector, so the bar never crowds.
pub fn reader_tools(
    top: Signal<Option<(u16, u16)>>,
    settings_open: Signal<bool>,
    leading: Option<AnyElement>,
) -> nsh_core::element::View {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(leading)
        .child(
            text(position_text(top))
                .min_w(px(0.0))
                .number_of_lines(1)
                .text_xs()
                .tabular_nums()
                .text_color(tokens::muted_text),
        )
        .child(crate::features::audio::surah_action(move || {
            top.get().map(|(surah, _)| surah)
        }))
        // A system symbol button, as its neighbours (back, search) are.
        .child(crate::ui::native_kit::native_icon_button(
            "textformat.size",
            crate::ui::icons::MORE,
            tr(keys::READER_SETTINGS),
            move || settings_open.set(true),
        ))
}

/// An iPhone (or iPad): the system navigation bar carries page buttons.
pub fn ios_phone() -> bool {
    os() == nsh_core::platform::Os::Ios && !is_desktop()
}

fn script_label(source: ArabicSource) -> eq_core::i18n::Key {
    match source {
        ArabicSource::Uthmani => keys::SETTINGS_READING_SCRIPT_UTHMANI,
        ArabicSource::AnnotatedUthmani => keys::SETTINGS_READING_SCRIPT_UTHMANI_ANNOTATED,
        ArabicSource::SimpleClean => keys::SETTINGS_READING_SCRIPT_SIMPLE_CLEAN,
        ArabicSource::IndoPak => keys::SETTINGS_READING_SCRIPT_INDOPAK,
        ArabicSource::Tajweed => keys::SETTINGS_READING_SCRIPT_TAJWEED,
    }
}

fn font_label(font: ArabicFont) -> eq_core::i18n::Key {
    match font {
        ArabicFont::Amiri => keys::SETTINGS_READING_FONT_AMIRI,
        ArabicFont::ScheherazadeNew => keys::SETTINGS_READING_FONT_SCHEHERAZADE,
        ArabicFont::NotoNaskhArabic => keys::SETTINGS_READING_FONT_NOTO,
        ArabicFont::KfgqpcHafs => keys::SETTINGS_READING_FONT_HAFS,
        ArabicFont::KfgqpcTahaV1 => keys::SETTINGS_READING_FONT_TAHA_V1,
        ArabicFont::KfgqpcTahaV1Bold => keys::SETTINGS_READING_FONT_TAHA_V1_BOLD,
    }
}

/// The sheet's Arabic size: A−, the size, A+. The size gives a soft
/// pulse as it changes, so the step reads even before the text reflows.
fn size_stepper(prefs: ReaderStore) -> Vec<AnyElement> {
    let beat = motion::handle();
    let step = move |grow: bool| {
        if grow {
            prefs.bigger();
        } else {
            prefs.smaller();
        }
        motion::release(&beat);
    };
    vec![
        button_with(
            "A−",
            ButtonVariant::Outline,
            ButtonSize::Small,
            move || !prefs.can_shrink(),
            Some(tr(keys::READER_SMALLER_ARABIC_TEXT)),
            move || step(false),
        )
        .into_element(),
        text(move || format!("{:.0}", prefs.font_size()))
            .bind_motion(&beat)
            .tabular_nums()
            .text_base()
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || nsh_base::theme().foreground)
            .min_w(px(40.0))
            .text_center()
            .into_element(),
        button_with(
            "A+",
            ButtonVariant::Outline,
            ButtonSize::Small,
            move || !prefs.can_grow(),
            Some(tr(keys::READER_LARGER_ARABIC_TEXT)),
            move || step(true),
        )
        .into_element(),
    ]
}

fn group(title: eq_core::i18n::Key, items: Vec<AnyElement>) -> impl IntoElement {
    view().gap(px(10.0)).child(section_title(t(title))).child(
        view()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_2()
            .children(items),
    )
}

/// The reader settings sheet: mode, script (the 5 sources; production
/// gates IndoPak and Tajweed as the web does), face, Arabic size.
pub fn settings_sheet(
    prefs: ReaderStore,
    open: Signal<bool>,
    change_mode: impl Fn(ReaderMode) + Copy + 'static,
) -> impl IntoElement {
    let side = if is_desktop() {
        Placement::Right
    } else {
        Placement::Bottom
    };
    sheet_of(open, side, move || {
        let env = data_environment();
        // Pop-up buttons, as a Mac inspector or an iOS form offers a
        // setting's values.
        let script_popup = || {
            crate::ui::native_kit::popup_choice(
                ArabicSource::ALL
                    .into_iter()
                    .map(|s| {
                        (
                            SharedString::from(tr(script_label(s))),
                            is_script_enabled(s, env),
                        )
                    })
                    .collect(),
                move || {
                    ArabicSource::ALL
                        .iter()
                        .position(|s| *s == prefs.script())
                        .unwrap_or(0)
                },
                move |at| {
                    if let Some(s) = ArabicSource::ALL.get(at) {
                        prefs.set_script(*s);
                    }
                },
                || view().into_element(),
            )
        };
        let font_popup = move || {
            let indopak = untracked(|| prefs.script() == ArabicSource::IndoPak);
            crate::ui::native_kit::popup_choice(
                ArabicFont::ALL
                    .into_iter()
                    .map(|f| (SharedString::from(tr(font_label(f))), !indopak))
                    .collect(),
                move || {
                    ArabicFont::ALL
                        .iter()
                        .position(|f| *f == prefs.arabic_font())
                        .unwrap_or(0)
                },
                move |at| {
                    if let Some(f) = ArabicFont::ALL.get(at) {
                        prefs.set_arabic_font(*f);
                    }
                },
                || view().into_element(),
            )
        };
        // Apple platforms pick a script and a face from the system's menu
        // button; elsewhere the chip rows.
        let mac = crate::ui::native_kit::on_macos() || crate::ui::native_kit::on_ios();
        let scripts = ArabicSource::ALL
            .into_iter()
            .map(|s| {
                choice_button(
                    t(script_label(s)),
                    tr(script_label(s)),
                    move || prefs.script() == s,
                    !is_script_enabled(s, env),
                    move || prefs.set_script(s),
                )
                .into_element()
            })
            .collect();
        let fonts = ArabicFont::ALL
            .into_iter()
            .map(|f| {
                choice_button(
                    t(font_label(f)),
                    tr(font_label(f)),
                    move || prefs.arabic_font() == f,
                    move || prefs.script() == ArabicSource::IndoPak,
                    move || prefs.set_arabic_font(f),
                )
                .into_element()
            })
            .collect();
        scroll()
            .flex_1()
            .child(
                view()
                    .gap_5()
                    .pb_6()
                    .child(section_title(t(keys::READER_SETTINGS)))
                    .child(group(
                        keys::READER_READING_MODE,
                        vec![mode_toggle(prefs, change_mode).into_element()],
                    ))
                    .child(divider())
                    .child(group(
                        keys::SETTINGS_READING_SCRIPT,
                        if mac { vec![script_popup()] } else { scripts },
                    ))
                    .child(group(
                        keys::SETTINGS_READING_ARABIC_FONT,
                        if mac {
                            vec![dynamic(font_popup).into_element()]
                        } else {
                            fonts
                        },
                    ))
                    .child(divider())
                    .child(group(keys::READER_ARABIC_TEXT_SIZE, size_stepper(prefs))),
            )
            .into_element()
    })
}
