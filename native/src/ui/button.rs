//! The app's buttons: one styled wrapper over `nsh_base::button`, with
//! the variants, sizes and the press, hover, focus and disabled states.

use nsh_base::{ButtonElement, button as base_button, theme};
use nsh_core::element::{ImageSrc, StyleRefinement};
use nsh_core::prelude::*;

use crate::ui::{motion, tokens};

/// What a button means. Primary stays scarce: one commitment per area.
#[derive(Clone, Copy, PartialEq, Default)]
pub enum ButtonVariant {
    /// The one emphasized commitment in a decision area.
    #[default]
    Primary,
    /// A quiet filled action (secondary emphasis).
    Secondary,
    /// An action that needs a clear boundary with less emphasis.
    Outline,
    /// Familiar, low-emphasis toolbar and inline actions.
    Ghost,
    /// Destructive commitment: delete, revoke.
    Danger,
}

/// How big a button is: typography, padding and hit target move together.
#[derive(Clone, Copy, PartialEq, Default)]
pub enum ButtonSize {
    /// Toolbars and dense rows.
    Small,
    /// The default.
    #[default]
    Medium,
    /// Prominent decisions, empty states.
    Large,
}

/// A button's geometry at one size: the visual height, the side padding,
/// the gap between an icon and the label, and the label's size. Touch
/// screens: 36 / 44 / 50 points tall with 14 / 18 / 22 points at the sides
/// and 15 / 16 / 17-point labels (the 44-point target comes from
/// [`touch_slop`], not a taller pill). Desktops: AppKit's control heights
/// (24, 28, 34) with 12-14-point labels.
#[derive(Clone, Copy)]
struct Metrics {
    height: f32,
    pad_x: f32,
    gap: f32,
    label: f32,
}

fn metrics(size: ButtonSize, touch: bool) -> Metrics {
    let (height, pad_x, gap, label) = match (size, touch) {
        (ButtonSize::Small, false) => (24.0, 8.0, 4.0, 12.0),
        (ButtonSize::Medium, false) => (28.0, 12.0, 6.0, 13.0),
        (ButtonSize::Large, false) => (34.0, 16.0, 6.0, 14.0),
        (ButtonSize::Small, true) => (36.0, 14.0, 6.0, 15.0),
        (ButtonSize::Medium, true) => (44.0, 18.0, 8.0, 16.0),
        (ButtonSize::Large, true) => (50.0, 22.0, 8.0, 17.0),
    };
    Metrics {
        height,
        pad_x,
        gap,
        label,
    }
}

/// The touch floor is a physical bound: 44 points on touch screens. A
/// control drawn smaller than that takes presses this far past its top
/// and bottom (and sides, when `narrow`), so the target stays 44 while the
/// visual stays compact. Nothing on the desktops (a pointer is precise).
pub fn touch_slop(visual: f32, narrow: bool) -> EdgeInsets {
    if is_desktop() || visual >= TOUCH_TARGET {
        return EdgeInsets::default();
    }
    let reach = px((TOUCH_TARGET - visual) / 2.0);
    let sides = if narrow { reach } else { px(0.0) };
    EdgeInsets {
        top: reach,
        right: sides,
        bottom: reach,
        left: sides,
    }
}

/// The smallest press target a finger gets on a touch screen.
pub const TOUCH_TARGET: f32 = 44.0;

/// Controls are pills (the web's §13 geometry, `--radius-pill`).
/// On the desktops a Mac push button's corners (6 points); touch screens
/// keep the web's pills.
fn corner() -> impl IntoReactive<Length> + use<> {
    move || {
        if is_desktop() {
            px(6.0).into()
        } else {
            crate::ui::tokens::radius_pill()
        }
    }
}

/// The keyboard focus ring every control draws: 2 points of the ring
/// color, 2 points out (`focus-visible:outline-2 outline-offset-2`).
pub fn focus_ring(s: StyleRefinement) -> StyleRefinement {
    s.outline(px(2.0))
        .outline_offset(px(2.0))
        .outline_color(crate::ui::tokens::focus_ring)
}

/// The eased state change every pressable control shares: colors, opacity,
/// shadow and the transform together over [`motion::FAST`], easing out.
/// (`motion::eased` gives two transition lists, and the later one replaces
/// the first, so only the transform would ease: this sets one list.)
pub fn feedback<S: Styled>(el: S) -> S {
    el.transition().duration(motion::FAST).ease_out()
}

/// The press shrink of a control, as an `.active` refinement, held still
/// when the user asked for reduced motion.
pub fn press_shrink(s: StyleRefinement) -> StyleRefinement {
    if reduce_motion() {
        s
    } else {
        motion::pressed(s)
    }
}

/// The press shrink of an icon-only control (a little deeper: it is
/// small), held still under reduced motion.
pub fn press_shrink_icon(s: StyleRefinement) -> StyleRefinement {
    if reduce_motion() {
        s
    } else {
        motion::pressed_icon(s)
    }
}

/// The app's primary action, medium: the default button.
pub fn button(
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    button_with(
        label,
        ButtonVariant::Primary,
        ButtonSize::Medium,
        false,
        None,
        on_press,
    )
}

/// The app's button with every choice open: variant, size, disabled, and
/// `name` (what screen readers hear when the label alone is not enough;
/// `None` names it from its label).
pub fn button_with(
    label: impl IntoReactive<SharedString>,
    variant: ButtonVariant,
    size: ButtonSize,
    disabled: impl IntoReactive<bool>,
    name: Option<&'static str>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    styled_button(label, variant, size, disabled, name, None, on_press)
}

/// The ink of an outline-family label: the primary foreground while
/// `chosen` holds (the label sits on the primary fill then).
fn chosen_ink(chosen: Reactive<bool>) -> impl Fn() -> AdaptiveColor + 'static {
    move || {
        if chosen.get() {
            theme().primary_foreground
        } else {
            theme().foreground
        }
    }
}

/// [`button_with`], its outline-family label inked by `chosen` when given.
fn styled_button(
    label: impl IntoReactive<SharedString>,
    variant: ButtonVariant,
    size: ButtonSize,
    disabled: impl IntoReactive<bool>,
    name: Option<&'static str>,
    chosen: Option<Reactive<bool>>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let touch = !is_desktop();
    let m = metrics(size, touch);
    let disabled = disabled.into_reactive();
    // The frame is decided once; the variants only add fill and a label.
    let base = move || {
        let named = base_button().on_press(on_press).disabled(disabled);
        let named = match name {
            Some(name) => named.accessibility_label(name),
            None => named,
        };
        named
            .hit_slop(touch_slop(m.height, false))
            .min_h(px(m.height))
            .px(px(m.pad_x))
            .gap(px(m.gap))
            .flex_row()
            .items_center()
            .justify_center()
            .rounded(corner())
            // A press dims and gives a felt shrink (held still under
            // reduced motion); colors and the shrink ease together.
            .active(|s| press_shrink(s.opacity(0.88)))
            .focus_visible(focus_ring)
            .disabled_style(|s| s.opacity(0.45))
    };
    let base = move || feedback(base());
    // Outline-family labels: full ink, or the primary foreground while a
    // choice is chosen (its fill is the primary then).
    let chosen = chosen.unwrap_or(Reactive::Static(false));
    let outline_ink = chosen_ink(chosen.clone());
    // Hover and press outrank `selected:`, so a chosen pill's hover and
    // press keep the primary family (its hover token) instead of the ink
    // tint, which would wash the fill out from under its label.
    let (hover_chosen, press_chosen) = (chosen.clone(), chosen);
    let outline_hover = move || -> AdaptiveColor {
        if hover_chosen.get() {
            tokens::primary_hover()
        } else {
            tokens::hover_tint()
        }
    };
    let outline_press = move || -> AdaptiveColor {
        if press_chosen.get() {
            tokens::primary_hover()
        } else {
            tokens::press_tint()
        }
    };
    // Variants are decided while building (an argument), not per state.
    match variant {
        // §35 primary: the primary fill, its hover token, 550 weight.
        ButtonVariant::Primary => base()
            .bg(move || theme().primary)
            .hover(|s| s.bg(tokens::primary_hover))
            .child(label_text(label, || theme().primary_foreground, size)),
        // §35 secondary: the surface with a hairline that strengthens.
        ButtonVariant::Secondary => base()
            .border_1()
            .border_color(move || theme().border)
            .bg(tokens::surface)
            .hover(|s| {
                s.bg(tokens::surface_hover)
                    .border_color(tokens::border_strong)
            })
            .active(|s| s.bg(tokens::press_tint))
            .child(label_text(label, || theme().foreground, size)),
        // The web's `outline-ink`: transparent with the strong hairline;
        // the quiet ink tint under the pointer, a deeper one pressed.
        ButtonVariant::Outline => base()
            .border_1()
            .border_color(tokens::border_strong)
            .bg(tokens::tint_rest)
            .hover(move |s| s.bg(outline_hover))
            .active(move |s| s.bg(outline_press))
            .child(label_text(label, outline_ink, size)),
        // Ghost: no frame at rest; the ink tint fades in under the pointer
        // and deepens pressed, so a quiet action still answers.
        ButtonVariant::Ghost => base()
            .bg(tokens::tint_rest)
            .hover(|s| s.bg(tokens::hover_tint))
            .active(|s| s.bg(tokens::press_tint))
            .child(label_text(label, outline_ink, size)),
        ButtonVariant::Danger => base()
            .bg(move || theme().destructive)
            .hover(|s| s.bg(move || theme().destructive.opacity(0.88)))
            .child(label_text(
                label,
                crate::ui::tokens::destructive_foreground,
                size,
            )),
    }
}

/// A button that runs a long action: disabled with `busy_label` while
/// `busy` holds, so a second press cannot start it twice.
pub fn loading_button(
    label: &'static str,
    busy_label: &'static str,
    variant: ButtonVariant,
    size: ButtonSize,
    busy: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    button_with(
        move || if busy() { busy_label } else { label },
        variant,
        size,
        busy,
        Some(label),
        on_press,
    )
}

/// A choice or toggle button: a pressed-in selected state (the accent
/// fill, the ring border) over the outline button; `name` is what screen
/// readers hear.
pub fn choice_button(
    label: impl IntoReactive<SharedString>,
    name: &'static str,
    selected: impl IntoReactive<bool>,
    disabled: impl IntoReactive<bool>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let selected = selected.into_reactive();
    styled_button(
        label,
        ButtonVariant::Outline,
        ButtonSize::Small,
        disabled,
        Some(name),
        Some(selected.clone()),
        on_press,
    )
    .selected(selected)
    // §38: the active pill carries the primary fill (and its label the
    // primary foreground, through `chosen_ink`).
    .selected_style(|s| {
        s.bg(move || theme().primary)
            .border_color(move || theme().primary)
    })
}

/// An icon button's fill (`iconButtonVariants`).
#[derive(Clone, Copy, PartialEq, Default)]
pub enum IconButtonVariant {
    /// Quiet: secondary ink, a hover fill.
    #[default]
    Ghost,
    /// The surface with a hairline.
    Secondary,
    /// The primary fill.
    Primary,
}

/// An icon button's size: target and glyph move together (phones 36/44/48
/// with 18/20/24 glyphs, the small disc reaching 44 through its slop;
/// desktops 24/28/32 with 14/16/18).
#[derive(Clone, Copy, PartialEq, Default)]
pub enum IconButtonSize {
    /// Dense rows.
    Small,
    /// The default.
    #[default]
    Medium,
    /// Prominent.
    Large,
}

fn icon_metrics(size: IconButtonSize) -> (f32, f32) {
    match (size, is_desktop()) {
        (IconButtonSize::Small, true) => (24.0, 14.0),
        (IconButtonSize::Medium, true) => (28.0, 16.0),
        (IconButtonSize::Large, true) => (32.0, 18.0),
        // Touch: the small disc is drawn at 36 and takes presses out to
        // the 44-point floor through its slop.
        (IconButtonSize::Small, false) => (36.0, 18.0),
        (IconButtonSize::Medium, false) => (44.0, 20.0),
        (IconButtonSize::Large, false) => (48.0, 24.0),
    }
}

/// A circular icon-only button: `svg_markup` stroked in `currentColor`,
/// `name` is what screen readers hear and tests press.
pub fn icon_button_with(
    svg_markup: &'static str,
    name: &'static str,
    variant: IconButtonVariant,
    size: IconButtonSize,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let (side, glyph) = icon_metrics(size);
    let frame = base_button()
        .on_press(on_press)
        .accessibility_label(name)
        .hit_slop(touch_slop(side, true))
        .size(px(side))
        .flex_row()
        .items_center()
        .justify_center()
        .rounded_full()
        // A group, so the glyph inks up with the frame's hover.
        .group()
        .active(press_shrink_icon)
        .focus_visible(focus_ring)
        .disabled_style(|s| s.opacity(0.45));
    let frame = feedback(frame);
    let (frame, ink): (ButtonElement, fn() -> AdaptiveColor) = match variant {
        // The quiet one (bookmark, share, close): a clear disc at rest, the
        // ink tint under the pointer, a deeper one pressed; the muted glyph
        // turns full ink while hovered.
        IconButtonVariant::Ghost => (
            frame
                .bg(tokens::tint_rest)
                .hover(|s| s.bg(tokens::hover_tint))
                .active(|s| s.bg(tokens::press_tint)),
            tokens::foreground_secondary,
        ),
        IconButtonVariant::Secondary => (
            frame
                .border_1()
                .border_color(move || theme().border)
                .bg(tokens::surface)
                .hover(|s| {
                    s.bg(tokens::surface_hover)
                        .border_color(tokens::border_strong)
                })
                .active(|s| s.bg(tokens::press_tint)),
            foreground,
        ),
        IconButtonVariant::Primary => (
            frame
                .bg(move || theme().primary)
                .hover(|s| s.bg(tokens::primary_hover))
                .active(|s| s.opacity(0.88)),
            primary_foreground,
        ),
    };
    let glyph_view = svg(ImageSrc::svg_markup(svg_markup))
        .size(px(glyph))
        .text_color(ink)
        .transition_colors()
        .duration(motion::FAST)
        .ease_out();
    let glyph_view = match variant {
        IconButtonVariant::Ghost => glyph_view.group_hover(|s| s.text_color(foreground)),
        _ => glyph_view,
    };
    frame.child(glyph_view)
}

fn foreground() -> AdaptiveColor {
    theme().foreground
}

fn primary_foreground() -> AdaptiveColor {
    theme().primary_foreground
}

/// A compact glyph-only action, for well-known symbols: `name` is what
/// screen readers hear and tests press.
pub fn icon_button(
    glyph: &'static str,
    name: &'static str,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    icon_frame(name, on_press).child(
        text(glyph)
            .text_base()
            .text_color(move || theme().foreground),
    )
}

/// A toolbar action drawn from an SVG icon (stroked in `currentColor`),
/// muted until hovered: the ghost, medium [`icon_button_with`].
pub fn icon_svg_button(
    svg_markup: &'static str,
    name: &'static str,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    icon_button_with(
        svg_markup,
        name,
        IconButtonVariant::Ghost,
        IconButtonSize::Medium,
        on_press,
    )
}

fn icon_frame(name: &'static str, on_press: impl Fn() + 'static) -> ButtonElement {
    let side = move || {
        if is_desktop() { px(28.0) } else { px(44.0) }
    };
    feedback(
        base_button()
            .on_press(on_press)
            .accessibility_label(name)
            .min_h(side)
            .min_w(side)
            .flex_row()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(tokens::tint_rest)
            .hover(|s| s.bg(tokens::hover_tint))
            .active(|s| press_shrink_icon(s.bg(tokens::press_tint)))
            .focus_visible(focus_ring)
            .disabled_style(|s| s.opacity(0.45)),
    )
}

fn label_text(
    label: impl IntoReactive<SharedString>,
    color: impl Fn() -> AdaptiveColor + 'static,
    size: ButtonSize,
) -> impl IntoElement {
    // AppKit sets control labels at 12-14 points; touch labels are
    // 15-17 so a tap target reads at body size (see [`metrics`]).
    text(label.into_reactive())
        .text_color(color)
        .font_weight(FontWeight::MEDIUM)
        .letter_spacing(px(-0.1))
        .number_of_lines(1)
        .text_size(px(metrics(size, !is_desktop()).label))
}
