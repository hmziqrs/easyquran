//! The popup family: menu, context menu, popover, hover card, tooltip.
//! One popup surface for all of them, so the anchored overlays do not
//! drift apart.

use nsh_base::{
    OpenChangeReason, PopoverEvent, button as base_button, context_menu, hover_card, menu,
    menu_item, menu_separator, popover, submenu, theme, tooltip,
};
use nsh_core::element::{ImageSrc, StyleRefinement, Text, View};
use nsh_core::prelude::*;

use crate::ui::motion;

/// The app's popup surface, shared by its menus, popovers and hover
/// cards: the popover tokens, one radius, one shadow.
pub fn popup_surface(s: StyleRefinement) -> StyleRefinement {
    s.min_w(px(160.0))
        .p_1()
        .rounded(crate::ui::tokens::radius_md)
        .border_1()
        .border_color(crate::ui::tokens::border_strong)
        .bg(move || theme().popover)
        .shadow_lg()
}

/// What a menu, popover or hover card sits on, on phones and desktops.
pub fn popup_backdrop(s: StyleRefinement) -> StyleRefinement {
    s.bg(crate::ui::tokens::backdrop())
}

/// The quiet entry the popup parts animate between their look and
/// [`POPUP_STARTING`] / [`POPUP_ENDING`]: a fade while they grow from 96%
/// (menus, popovers, hover cards). Calm, never a pop.
fn popup_motion_class() -> &'static str {
    "transition-all duration-150 ease-out"
}

/// Where a popup comes from: its first frame.
const POPUP_STARTING: &str = "opacity-0 scale-96";

/// Where a popup goes: the same state, quicker than it came, as system
/// menus leave.
const POPUP_ENDING: &str = "opacity-0 scale-96 duration-100";

/// The entrance of a floating surface the app draws itself (a dialog's
/// card, the palette's panel): a fade while it grows from 96%,
/// decelerating, over [`motion::BASE`]. Bind it on the surface with
/// `.bind_motion(&motion().entering(popups::surface_entering()))`; played
/// through `Motion`, it lands at once when the user asks for less motion.
pub fn surface_entering() -> MotionSpec {
    MotionSpec::new(KeyframeTiming::new(motion::BASE).easing(Easing::Bezier(0.2, 0.0, 0.0, 1.0)))
        .values(MotionChannel::Opacity, [0.0, 1.0])
        .values(MotionChannel::Scale, [0.96, 1.0])
}

/// The geometry and eased states every command row of a menu shares: the
/// hover tint and the press shrink ease over [`motion::FAST`].
fn menu_row<E: Styled>(row: E) -> E {
    motion::eased(row).px_2().py_1p5().rounded_sm()
}

/// A pressed menu row: its tint, and a settle far smaller than a
/// button's (a wide row shrunk by [`motion::PRESS_SCALE`] visibly pulls in
/// from both edges, and a phone's menu sheet is all wide rows), as the
/// palette's rows settle.
fn row_pressed(s: StyleRefinement) -> StyleRefinement {
    s.scale(0.99)
}

/// The closed control of a select, combobox or date picker: the framed
/// summary row with its chevron, which the base opens and places from.
pub fn popup_trigger_frame(
    summary: impl Fn() -> String + 'static,
    chevron: bool,
) -> impl IntoElement {
    let touch = !is_desktop();
    let frame = view()
        .min_h(move || px(if touch { 44.0 } else { 36.0 }))
        .px_3()
        .py_2()
        .flex_row()
        .items_center()
        .gap_2()
        .rounded(crate::ui::tokens::radius_pill)
        .border_1()
        .border_color(move || theme().border)
        .bg(crate::ui::tokens::surface);
    motion::eased(frame)
        .hover(|s| {
            s.border_color(crate::ui::tokens::border_strong)
                .bg(crate::ui::tokens::surface_raised)
        })
        .active(|s| motion::pressed(s.bg(crate::ui::tokens::surface_hover)))
        .focus(crate::ui::button::focus_ring)
        .child(
            text(summary)
                .flex_1()
                .text_sm()
                .number_of_lines(1)
                .text_color(move || theme().foreground),
        )
        .when(chevron, |v| {
            v.child(
                text("▾")
                    .text_xs()
                    .text_color(move || theme().muted_foreground),
            )
        })
}

/// One selectable command of a [`dropdown_menu`], a [`submenu_of`] or
/// [`context_menu_of`].
pub fn menu_entry(
    label: impl IntoReactive<SharedString>,
    on_select: impl Fn() + 'static,
) -> impl IntoElement {
    menu_row(menu_item().on_select(on_select))
        .hover(|s| s.bg(move || theme().accent))
        .active(|s| row_pressed(s.bg(move || theme().accent)))
        .focus(|s| s.bg(move || theme().accent))
        .disabled_style(|s| s.opacity(0.5))
        .child(
            text(label)
                .text_sm()
                .text_color(move || theme().popover_foreground),
        )
}

/// A command that destroys something: red text, still a normal item.
pub fn destructive_menu_entry(
    label: impl IntoReactive<SharedString>,
    on_select: impl Fn() + 'static,
) -> impl IntoElement {
    menu_row(menu_item().on_select(on_select))
        .hover(|s| s.bg(crate::ui::tokens::surface_hover))
        .active(|s| row_pressed(s.bg(crate::ui::tokens::surface_hover)))
        .focus(|s| s.bg(crate::ui::tokens::surface_hover))
        .disabled_style(|s| s.opacity(0.5))
        .child(text(label).text_sm().text_color(crate::ui::tokens::danger))
}

/// Where a checkable row's label starts: the row's padding, the check
/// slot and the gap.
const CHECK_COLUMN: f32 = 8.0 + 14.0 + 6.0;

/// [`menu_entry`] in a menu of checkable rows: its label starts in their
/// label column, past the check slot.
pub fn menu_entry_in_check_column(
    label: impl IntoReactive<SharedString>,
    on_select: impl Fn() + 'static,
) -> impl IntoElement {
    menu_row(menu_item().on_select(on_select))
        .pl(px(CHECK_COLUMN))
        .hover(|s| s.bg(move || theme().accent))
        .active(|s| row_pressed(s.bg(move || theme().accent)))
        .focus(|s| s.bg(move || theme().accent))
        .child(
            text(label)
                .text_sm()
                .text_color(move || theme().popover_foreground),
        )
}

/// A checkable command: `checked` is the app's; the mark is the app's.
pub fn checkable_menu_entry(
    label: impl IntoReactive<SharedString>,
    checked: Signal<bool>,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    let item = menu_item()
        .checked(move || Some(checked.get()))
        .close_on_select(false)
        .on_select(move || on_change(!checked.get_untracked()));
    // The check sits in a fixed leading slot (see [`CHECK_COLUMN`]), as AppKit's menu items keep
    // their state column: checked or not, every label starts at one edge.
    menu_row(item)
        .flex_row()
        .items_center()
        .gap_1p5()
        .hover(|s| s.bg(move || theme().accent))
        .active(|s| row_pressed(s.bg(move || theme().accent)))
        .focus(|s| s.bg(move || theme().accent))
        .child(
            text("✓")
                .w(px(14.0))
                .flex_none()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().popover_foreground)
                .style_when(move || !checked.get(), |s| s.invisible()),
        )
        .child(
            text(label)
                .text_sm()
                .text_color(move || theme().popover_foreground),
        )
}

/// A hairline between command groups of a menu.
pub fn menu_divider() -> impl IntoElement {
    menu_separator()
        .h(px(1.0))
        .my_1()
        .bg(move || theme().border)
}

/// A submenu opening off [`menu_entry`]-like rows of [`dropdown_menu`].
pub fn submenu_of(
    label: &'static str,
    items: impl IntoIterator<Item = SubmenuEntry>,
) -> impl IntoElement {
    submenu()
        .trigger(menu_entry(label, || ()))
        .children(items.into_iter().map(|entry| {
            let select = entry.on_select;
            let label = entry.label;
            if entry.destructive {
                destructive_menu_entry(label, select).into_element()
            } else {
                menu_entry(label, select).into_element()
            }
        }))
}

/// One command of a [`submenu_of`].
pub struct SubmenuEntry {
    /// What the row says.
    pub label: &'static str,
    /// What choosing it does.
    pub on_select: fn(),
    /// Destructive commands draw in the destructive color.
    pub destructive: bool,
}

/// The framed button a [`dropdown_menu`] or [`action_menu`] opens from.
fn dropdown_trigger(
    trigger_label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    motion::eased(
        base_button()
            .on_press(on_press)
            // The outline button's medium frame, so the trigger lines
            // up with the buttons beside it.
            .min_h(move || px(if is_desktop() { 36.0 } else { 44.0 }))
            .px_4()
            .flex_row()
            .items_center()
            .justify_center()
            .gap_1()
            .rounded(move || theme().radius)
            .border_1()
            .border_color(move || theme().input)
            .bg(move || theme().background),
    )
    .hover(|s| s.bg(move || theme().accent))
    .active(|s| motion::pressed(s.bg(move || theme().accent)))
    .focus_visible(|s| {
        s.outline(px(2.0))
            .outline_offset(px(2.0))
            .outline_color(move || theme().ring)
    })
    .child(
        text(trigger_label.into_reactive())
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || theme().foreground),
    )
}

/// The phone picker trigger (Android: it opens the system list dialog):
/// the field's pill on the surface with a hairline, the current choice
/// start-aligned and truncated, a trailing chevron-down. 36 points drawn,
/// a 44-point target through the hit slop.
fn picker_trigger(
    trigger_label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    const HEIGHT: f32 = 36.0;
    motion::eased(
        base_button()
            .on_press(on_press)
            .hit_slop(crate::ui::button::touch_slop(HEIGHT, false))
            .min_h(px(HEIGHT))
            .max_w(px(220.0))
            .pl_3p5()
            .pr_2p5()
            .flex_row()
            .items_center()
            .justify_start()
            .gap_1p5()
            .rounded(crate::ui::tokens::radius_pill)
            .border_1()
            .border_color(move || theme().border)
            .bg(crate::ui::tokens::surface),
    )
    .hover(|s| s.border_color(crate::ui::tokens::border_strong))
    .active(|s| motion::pressed(s.bg(crate::ui::tokens::surface_hover)))
    .focus_visible(crate::ui::button::focus_ring)
    .child(
        text(trigger_label.into_reactive())
            .flex_shrink(1.0)
            .min_w_0()
            .number_of_lines(1)
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || theme().foreground),
    )
    .child(
        svg(ImageSrc::svg_markup(crate::ui::icons::CHEVRON_DOWN))
            .flex_shrink_0()
            .size(px(16.0))
            .text_color(crate::ui::tokens::muted_text),
    )
}

/// A menu off a trigger: the overflow for secondary commands.
pub fn dropdown_menu(
    trigger_label: impl IntoReactive<SharedString>,
    items: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    menu()
        .offset(px(4.0))
        .popup_style(popup_surface)
        .popup_class(popup_motion_class())
        .popup_starting_class(POPUP_STARTING)
        .popup_ending_class(POPUP_ENDING)
        .backdrop_style(popup_backdrop)
        .trigger(dropdown_trigger(trigger_label, || ()))
        .children(items)
}

/// One command of an [`action_menu`] / [`action_icon_menu`]: drawn as a
/// menu row on the desktops, a button of the system's action sheet on
/// phones (UIAlertController, Android's list dialog).
#[derive(Clone)]
pub struct Action {
    label: SharedString,
    destructive: bool,
    checked: bool,
    run: std::rc::Rc<dyn Fn()>,
    /// A submenu's choices (iPhone: a nested `UIMenu`; elsewhere choosing
    /// the item shows them in a second list).
    children: Vec<Action>,
}

impl Action {
    /// A command saying `label` that runs `run` when chosen.
    pub fn new(label: impl Into<SharedString>, run: impl Fn() + 'static) -> Self {
        Self {
            label: label.into(),
            destructive: false,
            checked: false,
            run: std::rc::Rc::new(run),
            children: Vec::new(),
        }
    }

    /// A command saying `label` that offers `children`: a nested menu on
    /// the iPhone, a second list of choices titled `label` elsewhere.
    pub fn submenu(label: impl Into<SharedString>, children: Vec<Action>) -> Self {
        let label = label.into();
        let (title, list) = (label.clone(), children.clone());
        Self {
            children,
            ..Self::new(label, move || {
                show_action_sheet(Some(title.clone()), list.clone());
            })
        }
    }

    /// Drawn in the destructive color (a red button in the action sheet).
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    /// The current choice of a picker-like menu: a check on the row, a
    /// trailing check in the sheet's label.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    fn sheet_label(&self) -> SharedString {
        if self.checked {
            return SharedString::from(format!("{}  ✓", self.label));
        }
        self.label.clone()
    }

    fn into_row(self) -> AnyElement {
        let run = self.run;
        if self.destructive {
            return destructive_menu_entry(self.label, move || run()).into_element();
        }
        if self.checked {
            let on = signal(true);
            return checkable_menu_entry(self.label, on, move |_| run()).into_element();
        }
        menu_entry(self.label, move || run()).into_element()
    }
}

/// Phones present menus through the system's action sheet: the drawn menu
/// is a desktop control (on a phone it lands as a strip under the tab bar).
fn sheet_menus() -> bool {
    !is_desktop()
}

/// iPhone: the system's pull-down menu (`UIMenu`) from a native button,
/// titled `title` (with an up-down chevron) or showing `symbol` alone,
/// spoken as `name`. The items follow `actions` as they change; a choice
/// runs the action at its index in the current list.
fn ios_menu(
    title: Option<std::rc::Rc<dyn Fn() -> SharedString>>,
    symbol: &'static str,
    name: &'static str,
    actions: impl Fn() -> Vec<Action> + 'static,
) -> AnyElement {
    use crate::ui::native_kit::{MENU, tint_of};
    use nsh_core::{JsonValue, element::NativeEvent};
    let actions = std::rc::Rc::new(actions);
    let (labels, chosen) = (actions.clone(), actions.clone());
    let (checked, destructive, nested) = (actions.clone(), actions.clone(), actions);
    let titled = title.is_some();
    let mut el = nsh_core::element::native(MENU)
        .prop("items", move || {
            JsonValue::from(
                labels()
                    .iter()
                    .map(|a| a.label.to_string())
                    .collect::<Vec<_>>(),
            )
        })
        .prop("checked", move || marked(&checked(), |a| a.checked))
        .prop("destructive", move || {
            marked(&destructive(), |a| a.destructive)
        })
        .prop("children", move || {
            JsonValue::from(nested().iter().map(children_json).collect::<Vec<_>>())
        })
        .prop("symbol", JsonValue::from(symbol))
        .prop("placeholder", JsonValue::from(name))
        .prop("tint", move || {
            if titled {
                return tint_of(theme().foreground);
            }
            tint_of(crate::ui::tokens::muted_text())
        })
        .on_native_event(move |e: &NativeEvent| {
            let Some(at) = e.data["index"].as_u64() else {
                return;
            };
            let list = untracked(|| chosen());
            let Some(action) = list.get(at as usize) else {
                return;
            };
            let child = e.data["child"].as_u64().map(|c| c as usize);
            match child.and_then(|c| action.children.get(c)) {
                Some(choice) => (choice.run)(),
                None => (action.run)(),
            }
        });
    if let Some(title) = title {
        el = el.prop("title", move || JsonValue::from(title().to_string()));
    }
    el.self_center().into_element()
}

/// The indexes of `list` that `pick` marks, for a native menu's prop.
fn marked(list: &[Action], pick: fn(&Action) -> bool) -> nsh_core::JsonValue {
    nsh_core::JsonValue::from(
        list.iter()
            .enumerate()
            .filter(|(_, a)| pick(a))
            .map(|(at, _)| at as u64)
            .collect::<Vec<_>>(),
    )
}

/// An item's submenu for a native menu's `children` prop: its labels and
/// checked indexes (none: a plain item).
fn children_json(a: &Action) -> nsh_core::JsonValue {
    let items: Vec<String> = a.children.iter().map(|c| c.label.to_string()).collect();
    serde_json::json!({ "items": items, "checked": marked(&a.children, |c| c.checked) })
}

/// Shows `actions` in the system's action sheet, titled `title`, and runs
/// the chosen one.
pub fn show_action_sheet(title: Option<SharedString>, actions: Vec<Action>) {
    if actions.is_empty() {
        return;
    }
    spawn(async move {
        let mut sheet = nsh_base::alert_dialog().action_sheet();
        if let Some(title) = title {
            sheet = sheet.title(title);
        }
        for (i, a) in actions.iter().enumerate() {
            let id = SharedString::from(i.to_string());
            sheet = if a.destructive {
                sheet.destructive(id, a.sheet_label())
            } else {
                sheet.action(id, a.sheet_label())
            };
        }
        let cancel = crate::stores::locale::tr(eq_core::i18n::keys::NATIVE_CANCEL);
        let Ok(result) = sheet.cancel("cancel", cancel).show().await else {
            return;
        };
        let chosen = result
            .action
            .as_deref()
            .and_then(|id| id.parse::<usize>().ok())
            .and_then(|i| actions.get(i));
        if let Some(action) = chosen {
            (action.run)();
        }
    });
}

/// A framed button saying `trigger_label` that offers `actions` (made
/// when it opens): a drawn menu on the desktops, the system's action sheet
/// on phones.
pub fn action_menu(
    trigger_label: impl Fn() -> SharedString + 'static,
    actions: impl Fn() -> Vec<Action> + 'static,
) -> AnyElement {
    if crate::ui::native_kit::on_ios() {
        let label: std::rc::Rc<dyn Fn() -> SharedString> = std::rc::Rc::new(trigger_label);
        return ios_menu(Some(label), "chevron.up.chevron.down", "", actions);
    }
    if sheet_menus() {
        return picker_trigger(trigger_label, move || show_action_sheet(None, actions()))
            .into_element();
    }
    let label = std::rc::Rc::new(trigger_label);
    dynamic(move || {
        let label = label.clone();
        dropdown_menu(move || label(), rows(actions()))
    })
    .into_element()
}

fn rows(actions: Vec<Action>) -> Vec<AnyElement> {
    actions.into_iter().map(Action::into_row).collect()
}

/// A ghost icon button (`svg_markup`, spoken `name`) offering `actions`:
/// a drawn menu on the desktops, the system's action sheet on phones.
pub fn action_icon_menu(
    svg_markup: &'static str,
    name: &'static str,
    actions: impl Fn() -> Vec<Action> + 'static,
) -> AnyElement {
    use crate::ui::button::{IconButtonSize, IconButtonVariant, icon_button_with};
    if crate::ui::native_kit::on_ios() {
        let symbol = if svg_markup == crate::ui::icons::MORE {
            "ellipsis"
        } else {
            "ellipsis.circle"
        };
        return ios_menu(None, symbol, name, actions);
    }
    if sheet_menus() {
        return icon_button_with(
            svg_markup,
            name,
            IconButtonVariant::Ghost,
            IconButtonSize::Medium,
            move || show_action_sheet(None, actions()),
        )
        .into_element();
    }
    dynamic(move || icon_menu(svg_markup, name, rows(actions()))).into_element()
}

/// A ghost icon button (`svg_markup`, spoken `name`) opening a menu of
/// `items`: a row's secondary commands behind one visible "more" action.
pub fn icon_menu(
    svg_markup: &'static str,
    name: &'static str,
    items: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    use crate::ui::button::{IconButtonSize, IconButtonVariant, icon_button_with};
    menu()
        .offset(px(4.0))
        // A row's trailing "more": the menu opens toward the content, its
        // end on the button's, so it never runs past the window's edge.
        .align(nsh_core::overlay::Align::End)
        .popup_style(popup_surface)
        .popup_class(popup_motion_class())
        .popup_starting_class(POPUP_STARTING)
        .popup_ending_class(POPUP_ENDING)
        .backdrop_style(popup_backdrop)
        .trigger(icon_button_with(
            svg_markup,
            name,
            IconButtonVariant::Ghost,
            IconButtonSize::Medium,
            || (),
        ))
        .children(items)
}

/// Commands on the object under the pointer or finger: right click on the
/// desktops, a held finger on touch screens.
pub fn context_menu_of(
    anchored: impl IntoElement,
    items: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    context_menu()
        .popup_style(popup_surface)
        .popup_class(popup_motion_class())
        .popup_starting_class(POPUP_STARTING)
        .popup_ending_class(POPUP_ENDING)
        .backdrop_style(popup_backdrop)
        .trigger(anchored)
        .children(items)
}

/// [`context_menu_of`] whose rows are made by `items` each time the menu
/// opens, and again while it is open when a signal `items` reads changes:
/// for commands that follow data (the bookmark folders to save into, a
/// row's current state). Right click on the desktops, a held finger on
/// touch screens (a bottom sheet on phones). Rows are [`menu_entry`],
/// [`destructive_menu_entry`], [`checkable_menu_entry`] and
/// [`menu_divider`], each turned `.into_element()`.
///
/// ```ignore
/// context_menu_with(bookmark_button, move || {
///     folders.get().into_iter().map(|f| {
///         menu_entry(SharedString::from(f.name.clone()), move || save_into(&f.id))
///             .into_element()
///     }).collect()
/// })
/// ```
pub fn context_menu_with(
    anchored: impl IntoElement,
    items: impl Fn() -> Vec<AnyElement> + 'static,
) -> impl IntoElement {
    context_menu()
        .popup_style(popup_surface)
        .popup_class(popup_motion_class())
        .popup_starting_class(POPUP_STARTING)
        .popup_ending_class(POPUP_ENDING)
        .backdrop_style(popup_backdrop)
        .trigger(anchored)
        .child(dynamic(items))
}

/// Contextual controls that do not interrupt the task, anchored to
/// `trigger`.
pub fn popover_of(
    trigger: impl IntoElement,
    content: impl IntoElement,
    on_open_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    popover()
        .offset(px(6.0))
        .margin(px(8.0))
        .popup_style(popup_surface)
        .popup_class(popup_motion_class())
        .popup_starting_class(POPUP_STARTING)
        .popup_ending_class(POPUP_ENDING)
        .on_open_change(move |e: &PopoverEvent| {
            if let PopoverEvent::OpenChange(open, _) = e {
                on_open_change(*open);
            }
        })
        .trigger(trigger)
        .child(content)
}

/// A non-blocking preview that follows the pointer's rest on `trigger`.
pub fn hover_card_of(trigger: impl IntoElement, content: impl IntoElement) -> impl IntoElement {
    hover_card()
        .offset(px(6.0))
        .margin(px(8.0))
        .popup_style(popup_surface)
        .popup_class(popup_motion_class())
        .popup_starting_class(POPUP_STARTING)
        .popup_ending_class(POPUP_ENDING)
        .trigger(trigger)
        .child(content)
}

/// A short hint on hover: an unfamiliar symbol, a hidden shortcut. Attach
/// it to the element with `.tooltip(..)`; it never carries what a touch
/// user needs.
pub fn tooltip_of(hint: impl IntoReactive<SharedString>) -> nsh_base::TooltipElement {
    tooltip()
        .offset(px(6.0))
        .starting_class(POPUP_STARTING)
        .ending_class(POPUP_ENDING)
        // The bubble is the tooltip itself: it carries the transition its
        // starting and ending states animate through.
        .transition_opacity()
        .transition_transform()
        .duration(motion::FAST)
        .ease_out()
        .child(
            // The web's tooltip chip is inverted: foreground fill.
            view()
                .max_w(px(320.0))
                .px_3()
                .py_1p5()
                .rounded(crate::ui::tokens::radius_md)
                .bg(crate::ui::tokens::tooltip)
                .child(
                    text(hint)
                        .text_xs()
                        .text_color(crate::ui::tokens::tooltip_foreground),
                ),
        )
}

/// Whether a dismissal was a deliberate cancel (Escape, back, outside).
pub fn was_cancelled(reason: &OpenChangeReason) -> bool {
    matches!(
        reason,
        OpenChangeReason::Cancel | OpenChangeReason::PressOutside | OpenChangeReason::BackdropPress
    )
}

/// A card about a span of a text (an ayah's ornament), which has no frame
/// of its own: on the desktops it shows where the pointer rested on the
/// span (after the hint delay) and goes when the pointer leaves or
/// presses it; on touch screens a press on the span shows it there and a
/// press anywhere else (or back) hides it. `content` runs only while the
/// card shows, so a text with thousands of such spans builds no card until
/// one is asked for. The span's characters, and so the text's shaping,
/// are unchanged: the card is an overlay child of the span, outside its
/// text.
pub fn span_card_of(span: Text, content: impl Fn() -> AnyElement + 'static) -> Text {
    let open = signal(false);
    let card = overlay()
        .hint(nsh_core::overlay::HINT_DELAY)
        .placement(Placement::Top)
        .offset(px(10.0))
        .margin(px(8.0))
        .pointer_events(PointerEvents::None)
        .child(when(open, move || span_card_frame(content())));
    if is_desktop() {
        let card = card
            .on_hint_show(move |_: &HintReason| open.set(true))
            .on_hint_hide(move |_: &HintReason| open.set(false));
        return span.child(card);
    }
    let at = signal(Point::<Points>::default());
    let card = card
        .hint_open(move || Some(open.get()))
        .anchor_point(move || at.get())
        .on_press_outside(move |_: &Point<Points>| open.set(false))
        .on_cancel(move || open.set(false));
    span.on_press(move |e: &PressEvent| {
        at.set(e.page_position);
        open.set(true);
    })
    .child(card)
}

/// The card's frame: the popup surface's tokens, a reading card's
/// padding (the web's `rounded-lg border bg-surface px-4 py-3 shadow-lg`).
fn span_card_frame(content: AnyElement) -> View {
    view()
        .max_w(px(340.0))
        .px_4()
        .py_3()
        .rounded(crate::ui::tokens::radius_md)
        .border_1()
        .border_color(move || theme().border)
        .bg(crate::ui::tokens::surface)
        .shadow_lg()
        .child(content)
}
