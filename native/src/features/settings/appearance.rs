//! Appearance (PARITY J2; web `AppearanceSection.svelte`): interface
//! language, appearance mode, palette, the three custom seed colours,
//! Copy CSS and Reset. UI over `AppearanceStore` and the locale store.

use eq_core::i18n::{Key, Locale, keys};
use nsh_base::theme;
use nsh_core::{
    element::{AnyElement, View},
    prelude::*,
};

use super::{
    groups,
    kit::{CLOSE_ICON, Tone, action_row, check_row, control_row, group, group_header, group_note},
    pill, section_frame,
};
use crate::{
    features::downloads::rows::{caption, row_frame, row_label},
    shell::routes::SettingsSection,
    stores::{
        appearance::{AppearanceMode, AppearanceStore, SeedKey},
        locale::{self, t, tr},
    },
    ui::{
        button::{
            ButtonSize, ButtonVariant, IconButtonSize, IconButtonVariant, button_with,
            icon_button_with,
        },
        color::color_picker_of,
        popups::popover_of,
        text::{TextRole, role},
        toast::notify,
        tokens::{self, Palette, derive},
    },
};

fn mode_key(mode: AppearanceMode) -> Key {
    match mode {
        AppearanceMode::Light => keys::THEME_LIGHT,
        AppearanceMode::Dark => keys::THEME_DARK,
        AppearanceMode::System => keys::THEME_SYSTEM,
    }
}

fn palette_keys(palette: Palette) -> (Key, Key) {
    match palette {
        Palette::Sacred => (
            keys::SETTINGS_PALETTE_SACRED_LABEL,
            keys::SETTINGS_PALETTE_SACRED_NOTE,
        ),
        Palette::Ink => (
            keys::SETTINGS_PALETTE_INK_LABEL,
            keys::SETTINGS_PALETTE_INK_NOTE,
        ),
        Palette::Sepia => (
            keys::SETTINGS_PALETTE_SEPIA_LABEL,
            keys::SETTINGS_PALETTE_SEPIA_NOTE,
        ),
        Palette::Sapphire => (
            keys::SETTINGS_PALETTE_SAPPHIRE_LABEL,
            keys::SETTINGS_PALETTE_SAPPHIRE_NOTE,
        ),
    }
}

fn seed_key(key: SeedKey) -> Key {
    match key {
        SeedKey::Bg => keys::READER_BACKGROUND,
        SeedKey::Accent => keys::READER_ACCENT,
        SeedKey::Pop => keys::READER_POP,
    }
}

/// The color a seed falls back to (the palette's own token).
fn seed_fallback(key: SeedKey) -> Hsla {
    let color = match key {
        SeedKey::Bg => theme().background,
        SeedKey::Accent => theme().primary,
        SeedKey::Pop => theme().accent,
    };
    tokens::resolved(color)
}

fn to_hex(color: Hsla) -> String {
    let rgba = color.to_rgb();
    derive::to_hex(derive::Rgb {
        r: f64::from(rgba.r) * 255.0,
        g: f64::from(rgba.g) * 255.0,
        b: f64::from(rgba.b) * 255.0,
    })
}

fn row(label: Key, control: impl IntoElement) -> AnyElement {
    if segmented_rows() {
        return control_row(t(label), None, control);
    }
    row_frame()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_4()
        .child(row_label(t(label)))
        .child(control)
        .into_element()
}

/// The Mac's two- and three-value switches are segmented controls.
fn mac() -> bool {
    crate::ui::native_kit::on_macos() && is_desktop()
}

/// The two- and three-value switches are segmented controls on a Mac
/// desktop and on phones (UIKit's on iOS, Material's on Android); the other
/// desktops keep the web's pills.
fn segmented_rows() -> bool {
    mac() || !is_desktop()
}

fn language_row() -> AnyElement {
    if segmented_rows() {
        let control = crate::ui::native::segmented(
            Locale::ALL
                .into_iter()
                .map(|l| (SharedString::from(l.endonym()), l.endonym()))
                .collect(),
            tr(keys::SETTINGS_LANGUAGE),
            || {
                Locale::ALL
                    .iter()
                    .position(|l| *l == locale::locale())
                    .unwrap_or(0)
            },
            |at| {
                if let Some(l) = Locale::ALL.get(at) {
                    locale::set_locale(*l);
                }
            },
        );
        return row(keys::SETTINGS_LANGUAGE, control);
    }
    let pills = view()
        .flex_row()
        .gap_1p5()
        .children(Locale::ALL.into_iter().map(|l| {
            pill(
                SharedString::from(l.endonym()),
                l.endonym(),
                move || locale::locale() == l,
                move || locale::set_locale(l),
            )
        }));
    row(keys::SETTINGS_LANGUAGE, pills)
}

fn mode_row(store: AppearanceStore) -> AnyElement {
    if segmented_rows() {
        let control = dynamic(move || {
            let _ = locale::locale();
            crate::ui::native::segmented(
                AppearanceMode::ALL
                    .into_iter()
                    .map(|m| (SharedString::from(tr(mode_key(m))), tr(mode_key(m))))
                    .collect(),
                tr(keys::SETTINGS_SECTION_APPEARANCE),
                move || {
                    AppearanceMode::ALL
                        .iter()
                        .position(|m| *m == store.mode())
                        .unwrap_or(0)
                },
                move |at| {
                    if let Some(m) = AppearanceMode::ALL.get(at) {
                        store.set_mode(*m);
                    }
                },
            )
        });
        return row(keys::SETTINGS_SECTION_APPEARANCE, control);
    }
    let pills = view()
        .flex_row()
        .gap_1p5()
        .children(AppearanceMode::ALL.into_iter().map(|m| {
            pill(
                t(mode_key(m)),
                tr(mode_key(m)),
                move || store.mode() == m,
                move || store.set_mode(m),
            )
        }));
    row(keys::SETTINGS_SECTION_APPEARANCE, pills)
}

/// macOS: dark mode on black (the default, the palette's) or on the
/// system's gray window ground.
fn ground_row(store: AppearanceStore) -> AnyElement {
    let control = dynamic(move || {
        let _ = locale::locale();
        let black = tr(keys::SETTINGS_DARK_GROUND_BLACK);
        let gray = tr(keys::SETTINGS_DARK_GROUND_SYSTEM);
        crate::ui::native::segmented(
            vec![
                (SharedString::from(black), black),
                (SharedString::from(gray), gray),
            ],
            tr(keys::SETTINGS_DARK_GROUND),
            move || usize::from(store.system_gray_dark()),
            move |at| store.set_system_gray_dark(at == 1),
        )
    });
    control_row(t(keys::SETTINGS_DARK_GROUND), None, control)
}

/// A palette's swatch: its ground, framed.
fn swatch(p: Palette) -> View {
    view()
        .size(px(24.0))
        .flex_shrink_0()
        .rounded(tokens::radius_sm)
        .border_1()
        .border_color(tokens::border_strong)
        .bg(move || p.swatch())
}

/// Phones: the palettes as a checked list (swatch, name, note), one row
/// each, as a settings list offers a short choice.
fn palette_rows(store: AppearanceStore) -> Vec<AnyElement> {
    Palette::ALL
        .into_iter()
        .map(move |p| {
            let (label, note) = palette_keys(p);
            check_row(
                t(label),
                Some(caption(t(note)).number_of_lines(1)),
                Some(swatch(p).into_element()),
                move || store.palette() == p,
                move || store.set_palette(p),
            )
        })
        .collect()
}

fn palette_row(store: AppearanceStore) -> AnyElement {
    let options = Palette::ALL.into_iter().map(move |p| {
        let (label, note) = palette_keys(p);
        nsh_base::button()
            .on_press(move || store.set_palette(p))
            .accessibility_label(tr(label))
            .selected(move || store.palette() == p)
            .flex_row()
            .items_center()
            .gap_3()
            .px_3()
            .py(px(10.0))
            .min_w(px(200.0))
            .flex_1()
            // A selectable tile (the desktops; phones list the palettes).
            .rounded(tokens::radius_md)
            .border_1()
            .border_color(tokens::border_strong)
            .bg(tokens::surface)
            .transition()
            .duration(crate::ui::motion::FAST)
            .ease_out()
            .hover(|s| s.border_color(move || theme().border))
            .focus(crate::ui::button::focus_ring)
            .selected_style(|s| {
                s.border_color(move || theme().primary)
                    .bg(tokens::primary_soft)
            })
            .child(swatch(p))
            .child(
                view()
                    .flex_1()
                    .min_w_0()
                    .flex_col()
                    .child(role(t(label), TextRole::Caption).font_weight(FontWeight::MEDIUM))
                    .child(caption(t(note)).number_of_lines(1)),
            )
            .into_element()
    });
    row_frame()
        .child(view().flex_row().flex_wrap().gap_2().children(options))
        .into_element()
}

fn seed_row(store: AppearanceStore, key: SeedKey) -> AnyElement {
    let value = signal(seed_fallback(key));
    let current = move || store.prefs().seed(key).map(str::to_owned);
    let swatch = move || match current().as_deref().and_then(derive::parse_hex) {
        Some(rgb) => AdaptiveColor::from(rgb.to_hsla()),
        None => AdaptiveColor::from(seed_fallback(key)),
    };
    // A 28-point well on phones that takes presses out to 44; the
    // desktops' 24-point well.
    let side = if is_desktop() { 24.0 } else { 28.0 };
    let reach = px(if is_desktop() { 0.0 } else { 8.0 });
    let trigger = nsh_base::button()
        .accessibility_label(tr(keys::TWEAKS_COLOUR_INPUT))
        .size(px(side))
        .hit_slop(nsh_core::EdgeInsets {
            top: reach,
            right: reach,
            bottom: reach,
            left: reach,
        })
        .flex_shrink_0()
        .rounded(tokens::radius_sm)
        .border_1()
        .border_color(tokens::border_strong)
        .focus(crate::ui::button::focus_ring)
        .bg(swatch);
    let picker = view()
        .w(px(240.0))
        .p_3()
        .child(color_picker_of(value, move |c| {
            store.set_custom(key, Some(&to_hex(c)));
        }));
    let name = t(seed_key(key));
    row_frame()
        .flex_row()
        .items_center()
        .gap_3()
        .child(popover_of(trigger, picker, move |open| {
            if open {
                let start = current()
                    .as_deref()
                    .and_then(derive::parse_hex)
                    .map_or_else(|| seed_fallback(key), derive::Rgb::to_hsla);
                value.set(start);
            }
        }))
        .child(row_label(name).flex_1().min_w_0())
        .child(
            caption(move || {
                SharedString::from(current().unwrap_or_else(|| tr(keys::TWEAKS_PRESET).to_owned()))
            })
            .tabular_nums(),
        )
        .child(when(
            move || current().is_some(),
            move || {
                icon_button_with(
                    CLOSE_ICON,
                    tr(keys::TWEAKS_RESET_TO_PRESET),
                    IconButtonVariant::Ghost,
                    IconButtonSize::Small,
                    move || store.set_custom(key, None),
                )
                .into_element()
            },
        ))
        .into_element()
}

/// The custom colours: a seed per row, then Clear (greyed while nothing
/// is custom), the derived-theme note under the group.
fn custom_group(store: AppearanceStore) -> AnyElement {
    let mut rows: Vec<AnyElement> = SeedKey::ALL
        .into_iter()
        .map(move |k| seed_row(store, k))
        .collect();
    rows.push(action_row(
        t(keys::READER_CLEAR),
        Tone::Accent,
        move || !store.has_custom(),
        move || store.clear_custom(),
    ));
    group(
        Some(group_header(t(keys::READER_CUSTOM_COLOURS))),
        rows,
        Some(group_note(t(keys::READER_THEME_DERIVED_NOTE))),
    )
}

pub fn section() -> AnyElement {
    let store = AppearanceStore::get();
    let copied = signal(false);
    let copy_label = move || {
        if copied.get() {
            return SharedString::from(tr(keys::READER_COPIED));
        }
        SharedString::from(tr(keys::READER_COPY_CSS))
    };
    let copy = move || {
        drop(set_clipboard_text(store.css()));
        copied.set(true);
        notify(tr(keys::READER_COPIED));
        set_timeout(std::time::Duration::from_millis(1600), move || {
            copied.set(false);
        });
    };
    let general = group(
        None,
        [
            Some(language_row()),
            Some(mode_row(store)),
            mac().then(|| ground_row(store)),
        ]
        .into_iter()
        .flatten()
        .collect(),
        None,
    );
    let palette = if is_desktop() {
        group(
            Some(group_header(t(keys::SETTINGS_PALETTE))),
            vec![palette_row(store)],
            None,
        )
    } else {
        group(
            Some(group_header(t(keys::SETTINGS_PALETTE))),
            palette_rows(store),
            None,
        )
    };
    // Phones: the two page commands as whole rows of their own group;
    // desktops: push buttons at the page's trailing edge.
    let commands = if is_desktop() {
        view()
            .flex_row()
            .justify_end()
            .gap_2()
            .child(button_with(
                copy_label,
                ButtonVariant::Outline,
                ButtonSize::Medium,
                false,
                None,
                copy,
            ))
            .child(button_with(
                t(keys::READER_RESET),
                ButtonVariant::Outline,
                ButtonSize::Medium,
                false,
                None,
                move || store.reset(),
            ))
            .into_element()
    } else {
        group(
            None,
            vec![
                action_row(copy_label, Tone::Accent, || false, copy),
                action_row(
                    t(keys::READER_RESET),
                    Tone::Danger,
                    || false,
                    move || store.reset(),
                ),
            ],
            None,
        )
    };
    section_frame(
        SettingsSection::Appearance,
        keys::SETTINGS_APPEARANCE_INTRO,
        groups(vec![general, palette, custom_group(store), commands]),
    )
}
