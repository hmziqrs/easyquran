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

pub(crate) const CHECK_ICON: &str = lucide!(r#"<path d="M20 6 9 17l-5-5"/>"#);
const MINUS_ICON: &str = lucide!(r#"<path d="M5 12h14"/>"#);
const PLUS_ICON: &str = lucide!(r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#);
pub(crate) const CLOSE_ICON: &str = lucide!(r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#);

pub(crate) fn grouped_ground() -> AdaptiveColor {
    if os() == nsh_core::platform::Os::Android && !is_desktop() {
        return theme().background;
    }
    tokens::background_subtle()
}

fn note_inset() -> f32 {
    if is_desktop() { 4.0 } else { 16.0 }
}

pub(crate) fn group_header(label: impl IntoReactive<SharedString>) -> Text {
    role(label, TextRole::Caption)
        .font_weight(FontWeight::MEDIUM)
        .text_color(tokens::foreground_secondary)
        .px(px(note_inset()))
        .role(nsh_core::element::AccessibilityRole::Header)
}

pub(crate) fn group_note(label: impl IntoReactive<SharedString>) -> Text {
    caption(label).px(px(note_inset()))
}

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

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Tone {
    Accent,
    Danger,
}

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

pub(crate) fn control_row(
    label: impl IntoReactive<SharedString>,
    note: Option<Text>,
    control: impl IntoElement,
) -> AnyElement {
    trailing_row(label, note, view().flex_shrink_0().child(control))
}

fn text_value_row(label: impl IntoReactive<SharedString>, value: Text) -> AnyElement {
    trailing_row(
        label,
        None,
        view().flex_shrink(1.0).items_end().child(value),
    )
}

fn trailing_row(
    label: impl IntoReactive<SharedString>,
    note: Option<Text>,
    trailing: View,
) -> AnyElement {
    row_frame()
        .flex_row()
        .items_center()
        .gap_4()
        .child(
            view()
                .flex_1()
                .flex_col()
                .gap_0p5()
                .child(row_label(label))
                .children(note),
        )
        .child(trailing)
        .into_element()
}

const INLINE_VALUE_MAX: usize = 24;

pub(crate) fn value_row(
    label: impl Fn() -> SharedString + Copy + 'static,
    value: impl Fn() -> SharedString + Copy + 'static,
) -> AnyElement {
    dynamic(move || {
        if value().chars().count() > INLINE_VALUE_MAX {
            return row_frame()
                .gap_0p5()
                .child(row_label(label))
                .child(caption(value))
                .into_element();
        }
        text_value_row(label, caption(value).text_right())
    })
}

pub(crate) struct StepperNames {
    pub(crate) name: &'static str,
    pub(crate) shrink: &'static str,
    pub(crate) grow: &'static str,
}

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
