//! The grouped-list pieces the settings, account and auth pages share, so
//! every row, group header, footnote and command row has one height, one
//! inset and one type size: iOS Settings / Android settings on phones,
//! System Settings on the desktops.
//!
//! - [`group`]: an optional header, a [`list_card`] of rows, an optional
//!   footnote. Phones inset the header and footnote 16 points to line up
//!   with the row labels.
//! - [`action_row`]: a whole-row command (Sign out, Copy CSS) in the
//!   accent or danger ink, as a settings list sets one on phones.
//! - [`disclosure_row`]: a row that opens a page (chevron, optional value).
//! - [`check_row`]: one choice of a short list, checked when chosen.
//! - [`stepper`]: a compact − value + control for a number.

use nsh_base::theme;
use nsh_core::{element::AnyElement, prelude::*};

use crate::{
    features::downloads::rows::{caption, list_card, row_frame, row_label},
    ui::{
        button::{IconButtonSize, IconButtonVariant, icon_button_with},
        icons::lucide,
        motion,
        text::{TextRole, role},
        tokens,
    },
};

/// `check`.
pub(crate) const CHECK_ICON: &str = lucide!(r#"<path d="M20 6 9 17l-5-5"/>"#);
/// `minus`.
const MINUS_ICON: &str = lucide!(r#"<path d="M5 12h14"/>"#);
/// `plus`.
const PLUS_ICON: &str = lucide!(r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#);
/// `x`.
pub(crate) const CLOSE_ICON: &str = lucide!(r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#);

/// The side inset of a group's header and footnote: the row labels' on
/// phones (the card's own 16), a hair on the desktops.
fn note_inset() -> f32 {
    if is_desktop() { 4.0 } else { 16.0 }
}

/// A group's header: a quiet caption over the card.
pub(crate) fn group_header(label: impl IntoReactive<SharedString>) -> Text {
    role(label, TextRole::Caption)
        .font_weight(FontWeight::MEDIUM)
        .text_color(tokens::foreground_secondary)
        .px(px(note_inset()))
        .role(nsh_core::element::AccessibilityRole::Header)
}

/// A group's footnote: muted, under the card, inset like the header.
pub(crate) fn group_note(label: impl IntoReactive<SharedString>) -> Text {
    caption(label).px(px(note_inset()))
}

/// One group of a settings page: `header` over the card of `rows`, then
/// `note` under it. Empty `rows` draw no card.
pub(crate) fn group(header: Option<Text>, rows: Vec<AnyElement>, note: Option<Text>) -> AnyElement {
    let card = (!rows.is_empty()).then(|| list_card(rows));
    view()
        .w_full()
        .flex_col()
        .gap_2()
        .children(header)
        .children(card)
        .children(note)
        .into_element()
}

/// A pressable list row: the whole row takes the press, the quiet fill
/// answers under the pointer and the finger. `name` is what screen
/// readers hear.
pub(crate) fn pressable_row(
    name: impl Fn() -> SharedString + 'static,
    disabled: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
    content: impl IntoElement,
) -> AnyElement {
    nsh_base::button()
        .on_press(on_press)
        .disabled(disabled)
        .accessibility_label(move || Some(name()))
        .w_full()
        .transition_colors()
        .duration(motion::FAST)
        .ease_out()
        .hover(|s| s.bg(tokens::hover_tint))
        .active(|s| s.bg(tokens::press_tint))
        .focus_visible(crate::ui::button::focus_ring)
        .disabled_style(|s| s.opacity(0.45))
        .child(content)
        .into_element()
}

/// The ink of an [`action_row`].
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Tone {
    Accent,
    Danger,
}

/// A whole-row command in the accent or danger ink.
pub(crate) fn action_row(
    label: impl Fn() -> SharedString + Clone + 'static,
    tone: Tone,
    disabled: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    let ink = move || match tone {
        Tone::Accent => theme().primary,
        Tone::Danger => tokens::danger(),
    };
    pressable_row(
        label.clone(),
        disabled,
        on_press,
        row_frame()
            .flex_row()
            .items_center()
            .child(role(label, TextRole::Body).flex_1().text_color(ink)),
    )
}

/// A row that opens a page: label, optional trailing value, chevron.
pub(crate) fn disclosure_row(
    label: impl Fn() -> SharedString + Clone + 'static,
    value: Option<AnyElement>,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    pressable_row(
        label.clone(),
        || false,
        on_press,
        row_frame()
            .flex_row()
            .items_center()
            .gap_3()
            .child(row_label(label).flex_1().min_w_0())
            .children(value)
            .child(crate::ui::nav::chevron()),
    )
}

/// One choice of a short list: optional leading mark, label and note,
/// the check while `selected` holds.
pub(crate) fn check_row(
    label: impl Fn() -> SharedString + Clone + 'static,
    note: Option<Text>,
    leading: Option<AnyElement>,
    selected: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    pressable_row(
        label.clone(),
        || false,
        on_press,
        row_frame()
            .flex_row()
            .items_center()
            .gap_3()
            .children(leading)
            .child(
                view()
                    .flex_1()
                    .min_w_0()
                    .flex_col()
                    .gap_0p5()
                    .child(row_label(label))
                    .children(note),
            )
            .child(
                svg(nsh_core::element::ImageSrc::svg_markup(CHECK_ICON))
                    .size(px(18.0))
                    .flex_shrink_0()
                    .text_color(move || theme().primary)
                    .opacity(move || if selected() { 1.0_f32 } else { 0.0 }),
            ),
    )
    .into_element()
}

/// A label leading and `control` trailing on one row; `note` under the
/// label.
pub(crate) fn control_row(
    label: impl IntoReactive<SharedString>,
    note: Option<Text>,
    control: impl IntoElement,
) -> AnyElement {
    row_frame()
        .flex_row()
        .items_center()
        .gap_4()
        .child(
            view()
                .flex_1()
                .min_w_0()
                .flex_col()
                .gap_0p5()
                .child(row_label(label))
                .children(note),
        )
        .child(view().flex_shrink_0().child(control))
        .into_element()
}

/// The spoken names of a [`stepper`]: the whole control, then its −
/// and + buttons (each says what it does, not the same name twice).
pub(crate) struct StepperNames {
    pub(crate) name: &'static str,
    pub(crate) shrink: &'static str,
    pub(crate) grow: &'static str,
}

/// A compact stepper: − value + (round buttons, the value in tabular
/// figures between them).
pub(crate) fn stepper(
    names: StepperNames,
    value: impl Fn() -> SharedString + 'static,
    can_shrink: impl Fn() -> bool + 'static,
    can_grow: impl Fn() -> bool + 'static,
    shrink: impl Fn() + 'static,
    grow: impl Fn() + 'static,
) -> AnyElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .label(names.name)
        .child(
            icon_button_with(
                MINUS_ICON,
                names.shrink,
                IconButtonVariant::Secondary,
                IconButtonSize::Small,
                shrink,
            )
            .disabled(move || !can_shrink()),
        )
        .child(
            role(value, TextRole::Caption)
                .tabular_nums()
                .min_w(px(44.0))
                .text_center()
                .text_color(tokens::foreground_secondary),
        )
        .child(
            icon_button_with(
                PLUS_ICON,
                names.grow,
                IconButtonVariant::Secondary,
                IconButtonSize::Small,
                grow,
            )
            .disabled(move || !can_grow()),
        )
        .into_element()
}
