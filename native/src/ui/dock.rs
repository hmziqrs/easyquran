use nsh_base::dock::{DockAreaLayout, DockPanel, DockTab, dock_area};
use nsh_base::theme;
use nsh_core::prelude::*;

pub struct DockPanelSpec {
    pub key: &'static str,
    pub title: &'static str,
    pub content: SharedString,
}

pub fn dock_workspace(
    panels: Vec<DockPanelSpec>,
    layout: Signal<DockAreaLayout>,
) -> nsh_base::DockAreaElement {
    let keys = panels
        .iter()
        .map(|panel| (panel.key.to_string(), panel.title.to_string()))
        .collect::<Vec<_>>();
    let contents = panels
        .iter()
        .map(|panel| (panel.key.to_string(), panel.content.clone()))
        .collect::<Vec<_>>();
    dock_area()
        .layout(move || layout.get())
        .on_layout_change(move |next: &DockAreaLayout| layout.set(next.clone()))
        .size_full()
        .tab_bar_class("flex-row items-center gap-1 px-2 h-9 border-b border-border bg-muted")
        .tab_class(
            "px-3 h-full flex-row items-center justify-center rounded-t-md text-xs \
             text-muted-foreground transition-colors duration-150 ease-out \
             hover:text-foreground hover:bg-accent selected:bg-card \
             selected:text-foreground selected:font-medium",
        )
        .handle_class(
            "w-1 bg-border transition-colors duration-150 ease-out group-hover:bg-ring \
             group-active:bg-ring",
        )
        .handle_thumb_class(
            "h-8 w-1 rounded-full bg-muted-foreground opacity-0 group-hover:opacity-60 \
             transition-opacity",
        )
        .render_tab(move |tab: &DockTab| {
            let key = tab.panel.to_string();
            let title = keys
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, title)| title.clone())
                .unwrap_or_else(|| key.clone());
            let active = tab.active;
            view()
                .px_3()
                .h_full()
                .flex_row()
                .items_center()
                .justify_center()
                .rounded_t(move || theme().radius)
                .style_when(active, |s| s.bg(move || theme().card))
                .child(
                    text(title)
                        .text_xs()
                        .font_weight(if tab.active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(move || theme().foreground),
                )
        })
        .render_panel(move |panel: &DockPanel| {
            let key = panel.id.to_string();
            let body = contents
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, body)| body.clone())
                .unwrap_or_default();
            view()
                .flex_1()
                .p_3()
                .bg(move || theme().card)
                .text_color(move || theme().card_foreground)
                .child(
                    text(body)
                        .text_sm()
                        .text_color(move || theme().card_foreground),
                )
        })
}
