use nsh_base::{
    OpenChangeReason, PopoverEvent, button as base_button, context_menu, hover_card, menu,
    menu_item, menu_separator, popover, submenu, theme, tooltip,
};
use nsh_core::element::{ImageSrc, StyleRefinement, Text, View};
use nsh_core::prelude::*;

use crate::ui::motion;

pub fn popup_surface(s: StyleRefinement) -> StyleRefinement {
    s.min_w(px(160.0))
        .p_1()
        .rounded(crate::ui::tokens::radius_md)
        .border_1()
        .border_color(crate::ui::tokens::border_strong)
        .bg(move || theme().popover)
        .shadow_lg()
}

pub fn popup_backdrop(s: StyleRefinement) -> StyleRefinement {
    s.bg(crate::ui::tokens::backdrop())
}

fn popup_motion_class() -> &'static str {
    "transition-all duration-150 ease-out"
}

const POPUP_STARTING: &str = "opacity-0 scale-96";

const POPUP_ENDING: &str = "opacity-0 scale-96 duration-100";

pub fn surface_entering() -> MotionSpec {
    MotionSpec::new(KeyframeTiming::new(motion::BASE).easing(Easing::Bezier(0.2, 0.0, 0.0, 1.0)))
        .values(MotionChannel::Opacity, [0.0, 1.0])
        .values(MotionChannel::Scale, [0.96, 1.0])
}

fn menu_row<E: Styled>(row: E) -> E {
    motion::eased(row).px_2().py_1p5().rounded_sm()
}

fn row_pressed(s: StyleRefinement) -> StyleRefinement {
    s.scale(0.99)
}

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

const CHECK_COLUMN: f32 = 8.0 + 14.0 + 6.0;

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

pub fn checkable_menu_entry(
    label: impl IntoReactive<SharedString>,
    checked: Signal<bool>,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    let item = menu_item()
        .checked(move || Some(checked.get()))
        .close_on_select(false)
        .on_select(move || on_change(!checked.get_untracked()));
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

pub fn menu_divider() -> impl IntoElement {
    menu_separator()
        .h(px(1.0))
        .my_1()
        .bg(move || theme().border)
}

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

pub struct SubmenuEntry {
    pub label: &'static str,
    pub on_select: fn(),
    pub destructive: bool,
}

fn dropdown_trigger(
    trigger_label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    motion::eased(
        base_button()
            .on_press(on_press)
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

#[derive(Clone)]
pub struct Action {
    label: SharedString,
    destructive: bool,
    checked: bool,
    run: std::rc::Rc<dyn Fn()>,
    children: Vec<Action>,
}

impl Action {
    pub fn new(label: impl Into<SharedString>, run: impl Fn() + 'static) -> Self {
        Self {
            label: label.into(),
            destructive: false,
            checked: false,
            run: std::rc::Rc::new(run),
            children: Vec::new(),
        }
    }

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

    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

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

fn sheet_menus() -> bool {
    !is_desktop()
}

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

fn marked(list: &[Action], pick: fn(&Action) -> bool) -> nsh_core::JsonValue {
    nsh_core::JsonValue::from(
        list.iter()
            .enumerate()
            .filter(|(_, a)| pick(a))
            .map(|(at, _)| at as u64)
            .collect::<Vec<_>>(),
    )
}

fn children_json(a: &Action) -> nsh_core::JsonValue {
    let items: Vec<String> = a.children.iter().map(|c| c.label.to_string()).collect();
    serde_json::json!({ "items": items, "checked": marked(&a.children, |c| c.checked) })
}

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

pub fn icon_menu(
    svg_markup: &'static str,
    name: &'static str,
    items: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    use crate::ui::button::{IconButtonSize, IconButtonVariant, icon_button_with};
    menu()
        .offset(px(4.0))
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

pub fn tooltip_of(hint: impl IntoReactive<SharedString>) -> nsh_base::TooltipElement {
    tooltip()
        .offset(px(6.0))
        .starting_class(POPUP_STARTING)
        .ending_class(POPUP_ENDING)
        .transition_opacity()
        .transition_transform()
        .duration(motion::FAST)
        .ease_out()
        .child(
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

pub fn was_cancelled(reason: &OpenChangeReason) -> bool {
    matches!(
        reason,
        OpenChangeReason::Cancel | OpenChangeReason::PressOutside | OpenChangeReason::BackdropPress
    )
}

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
