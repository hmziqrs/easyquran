use nsh_core::mobile::{TabBarItem, tab_bar};
use nsh_core::prelude::*;

use crate::ui::motion;

pub fn tab_item(title: &'static str, icon: Option<&'static str>) -> TabBarItem {
    let item = TabBarItem::new(title);
    match icon {
        Some(icon) => item.icon(icon),
        None => item,
    }
}

pub fn mobile_tab_bar(items: Vec<TabBarItem>, selected: Signal<u32>) -> impl IntoElement {
    tab_bar()
        .items(items)
        .selected_index(selected)
        .on_change(move |index: &u32| selected.set(*index))
}

pub struct ThemedTab {
    pub label: &'static str,
    pub svg: &'static str,
    pub test_id: &'static str,
}

pub fn themed_tab_bar(tabs: Vec<ThemedTab>, selected: Signal<u32>) -> impl IntoElement {
    use nsh_base::theme;
    use nsh_core::element::ImageSrc;

    let mut bar = view()
        .w_full()
        .flex_row()
        .pt_2()
        .pb_safe_area_plus(px(8.0))
        .border_t_1()
        .border_color(move || theme().border)
        .bg(move || theme().background);
    for (index, tab) in tabs.into_iter().enumerate() {
        let index = index as u32;
        let on = move || selected.get() == index;
        let color = move || {
            if on() {
                theme().primary
            } else {
                theme().muted_foreground
            }
        };
        bar = bar.child(
            view()
                .test_id(tab.test_id)
                .accessible(true)
                .label(tab.label)
                .flex_1()
                .min_h(px(crate::ui::button::TOUCH_TARGET))
                .items_center()
                .gap_1()
                .group()
                .on_press(move || selected.set(index))
                .child(
                    view()
                        .w(px(56.0))
                        .h(px(32.0))
                        .rounded_full()
                        .items_center()
                        .justify_center()
                        .bg(move || {
                            if on() {
                                theme().primary.opacity(0.14)
                            } else {
                                theme().primary.opacity(0.0)
                            }
                        })
                        .transition()
                        .duration(motion::BASE)
                        .ease_out()
                        .group_hover(move |s| {
                            s.bg(move || {
                                if on() {
                                    theme().primary.opacity(0.18)
                                } else {
                                    theme().primary.opacity(0.08)
                                }
                            })
                        })
                        .group_active(|s| {
                            crate::ui::button::press_shrink_icon(
                                s.bg(move || theme().primary.opacity(0.2)),
                            )
                        })
                        .child(
                            svg(ImageSrc::svg_markup(tab.svg))
                                .size(px(22.0))
                                .text_color(color)
                                .transition_colors()
                                .duration(motion::BASE)
                                .ease_out(),
                        ),
                )
                .child(
                    text(tab.label)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .number_of_lines(1)
                        .text_color(color)
                        .transition_colors()
                        .duration(motion::BASE)
                        .ease_out(),
                ),
        );
    }
    bar
}
