//! The Yours widget column (web `yours/+page.svelte`, `lib/home/layout.svelte.ts`,
//! `reading-choice.svelte.ts`): the first-run reading choice, the hidden
//! widgets while editing, and the visible widgets in the stored layout's
//! order, each with move up / move down / hide while editing.

use eq_core::{
    i18n::{Key, keys},
    quran::catalogue,
    store::home::{HOME_WIDGETS, HomeWidget},
};
use nsh_base::theme;
use nsh_core::{
    JsonValue,
    color::Rgba,
    element::{AnyElement, NativeEvent},
    prelude::*,
};

use super::{
    bookmarks_preview, cards::cards_section, continue_threads::continue_threads,
    goals::reading_goals, history::thread_history, insights::reading_insights,
    notes::notes_preview, section_head,
};
use crate::{
    features::{
        bookmarks::{DOWN_ICON, UP_ICON, shelf},
        daily_ayah::daily_widget,
    },
    stores::{
        home::{
            self as home_store, HomeData, ReadingChoice, choose_reading, reading_choice,
            suggested_choice, translation_for_language,
        },
        locale::{t, tr},
    },
    ui::{
        button::{
            ButtonSize, ButtonVariant, IconButtonSize, IconButtonVariant, button_with,
            choice_button, icon_button_with,
        },
        layout::eyebrow,
    },
};

/// The default `recents` count (`defaultCount`).
const RECENTS_DEFAULT: i64 = 5;

pub(super) fn widget_title(id: &str) -> Key {
    match id {
        "continue-reading" => keys::READER_INDEX_YOURS_CONTINUE,
        "recents" => keys::READER_THREADS_HISTORY,
        "notes" => keys::READER_WIDGET_NOTES_TITLE,
        "most-read" => keys::READER_WIDGET_MOST_READ_TITLE,
        "daily-ayah" => keys::READER_WIDGET_DAILY_AYAH_TITLE,
        "cards" => keys::READER_CARDS_TITLE,
        _ => keys::NAV_BOOKMARKS,
    }
}

pub(super) fn pill(
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    button_with(
        label,
        ButtonVariant::Outline,
        ButtonSize::Small,
        false,
        None,
        on_press,
    )
}

fn known(id: &str) -> Option<&'static str> {
    HOME_WIDGETS.iter().find(|s| s.0 == id).map(|s| s.0)
}

// --- first-run reading choice ---------------------------------------------------

fn choice_options() -> Vec<(ReadingChoice, String)> {
    let mut out = vec![(
        ReadingChoice::Arabic,
        tr(keys::READER_HOME_READ_IN_ARABIC).to_owned(),
    )];
    let mut push = |choice: ReadingChoice| {
        let ReadingChoice::Translation(id) = &choice else {
            return;
        };
        if out.iter().any(|(c, _)| *c == choice) {
            return;
        }
        let language = catalogue::translation(id)
            .map(|t| t.language.clone())
            .unwrap_or_default();
        let label = crate::features::bookmarks::fmt(
            keys::READER_HOME_READ_IN_WITH,
            &[("language", language.into())],
        );
        out.push((choice, label));
    };
    push(suggested_choice());
    if let Some(en) = translation_for_language("en") {
        push(ReadingChoice::Translation(en));
    }
    out
}

/// One line, until a pick persists; it never returns. Phones: a small
/// caption over a full-width segmented control (equal segments);
/// desktops: the caption, then a compact control on the same line. No
/// segment starts chosen: a tap picks and the line goes.
pub(super) fn reading_choice_line() -> impl IntoElement {
    let options = choice_options();
    let many = options.len() > 1;
    when(
        move || reading_choice().is_none() && many,
        move || {
            let wide = !is_desktop();
            let choices: Vec<ReadingChoice> = options.iter().map(|(c, _)| c.clone()).collect();
            let items = options
                .iter()
                .map(|(_, label)| (SharedString::from(label.clone()), None))
                .collect();
            let control = segmented_row(
                items,
                tr(keys::READER_HOME_READ_IN),
                || None,
                move |at| {
                    if let Some(choice) = choices.get(at) {
                        choose_reading(choice.clone());
                    }
                },
                wide,
            );
            let line = view().w_full().gap_2();
            let line = if wide {
                line.flex_col()
            } else {
                line.flex_row().flex_wrap().items_center()
            };
            line.child(eyebrow(t(keys::READER_HOME_READ_IN)))
                .child(control)
                .into_element()
        },
    )
}

/// The theme's accent as `[r, g, b]` from 0 to 1, the tint the system
/// segmented control takes (as `ui::native::segmented` tints its own).
fn segment_tint() -> JsonValue {
    let primary = theme().primary;
    let c = Rgba::from(if dark() { primary.dark } else { primary.light });
    JsonValue::from(vec![f64::from(c.r), f64::from(c.g), f64::from(c.b)])
}

/// A segmented switch over `items` (each a label and, for a fixed label,
/// what screen readers hear; `None` speaks the label). `wide` spans the
/// content width with equal segments, as iOS lays out a primary switch on
/// a phone; otherwise the control keeps its compact intrinsic width. The
/// system control on an iPhone and a Mac, outline pills elsewhere.
/// `selected` is read tracked (`None`: no segment chosen); `on_select`
/// gets the index.
pub(super) fn segmented_row(
    items: Vec<(SharedString, Option<&'static str>)>,
    spoken: &'static str,
    selected: impl Fn() -> Option<usize> + Copy + 'static,
    on_select: impl Fn(usize) + 'static,
    wide: bool,
) -> AnyElement {
    let on_select = std::rc::Rc::new(on_select);
    if crate::ui::native::native_controls() {
        let names: Vec<String> = items.iter().map(|(item, _)| item.to_string()).collect();
        let control = nsh_core::element::native(crate::ui::native::SEGMENTED)
            .prop("items", JsonValue::from(names))
            .prop("selected", move || {
                JsonValue::from(
                    selected()
                        .and_then(|at| i64::try_from(at).ok())
                        .unwrap_or(-1),
                )
            })
            .prop("tint", segment_tint)
            .on_native_event(move |e: &NativeEvent| {
                if &*e.name == "change"
                    && let Some(at) = e.data["index"]
                        .as_u64()
                        .and_then(|at| usize::try_from(at).ok())
                {
                    on_select(at);
                }
            });
        if wide {
            // A width from the style wins over the component's own size.
            return view()
                .w_full()
                .label(spoken)
                .child(control.w_full())
                .into_element();
        }
        return view()
            .self_start()
            .label(spoken)
            .child(control.flex_shrink_0())
            .into_element();
    }
    let row = view().flex_row().items_stretch().label(spoken);
    let row = if wide {
        row.w_full().gap_2()
    } else {
        row.self_start().gap_1()
    };
    row.children(
        items
            .into_iter()
            .enumerate()
            .map(move |(at, (item, name))| {
                let pick = on_select.clone();
                let press = move || pick(at);
                let chosen = move || selected() == Some(at);
                let button = match name {
                    Some(name) => choice_button(item, name, chosen, false, press),
                    None => button_with(
                        item,
                        ButtonVariant::Outline,
                        ButtonSize::Small,
                        false,
                        None,
                        press,
                    ),
                };
                if wide {
                    return button.flex_1().min_w(px(0.0)).into_element();
                }
                button.into_element()
            }),
    )
    .into_element()
}

// --- editing ---------------------------------------------------------------------

fn edit_controls(id: &'static str, index: usize, last: usize) -> AnyElement {
    let arrow = |icon: &'static str, name: &'static str, disabled: bool, by: i64| {
        icon_button_with(
            icon,
            name,
            IconButtonVariant::Ghost,
            IconButtonSize::Small,
            move || {
                home_store::move_widget(id, by);
            },
        )
        .disabled(disabled)
    };
    view()
        .flex_row()
        .items_center()
        .gap_1()
        .child(arrow(
            UP_ICON,
            tr(keys::READER_HOME_MOVE_UP),
            index == 0,
            -1,
        ))
        .child(arrow(
            DOWN_ICON,
            tr(keys::READER_HOME_MOVE_DOWN),
            index == last,
            1,
        ))
        .child(pill(t(keys::READER_HOME_HIDE), move || {
            home_store::toggle_widget(id)
        }))
        .into_element()
}

/// The hidden widgets, each a pill that shows it again (editing only).
pub(super) fn hidden_widgets(data: Signal<HomeData>, editing: Signal<bool>) -> impl IntoElement {
    // Nothing while not editing (an empty box would take a section gap).
    dynamic(move || {
        if !editing.get() {
            return None;
        }
        let hidden: Vec<&'static str> = data.with(|d| {
            d.layout
                .iter()
                .filter(|w| !w.visible)
                .filter_map(|w| known(&w.id))
                .collect()
        });
        // Nothing hidden: no "Hidden" heading over an empty row.
        if hidden.is_empty() {
            return None;
        }
        Some(
            view()
                .w_full()
                .flex_col()
                .gap_2()
                .child(eyebrow(t(keys::READER_HOME_HIDDEN)))
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap_1p5()
                        .children(hidden.into_iter().map(|id| {
                            pill(
                                SharedString::from(format!("{} +", tr(widget_title(id)))),
                                move || home_store::toggle_widget(id),
                            )
                            .into_element()
                        })),
                )
                .into_element(),
        )
    })
}

// --- widgets ---------------------------------------------------------------------

fn section(id: &'static str, controls: Option<AnyElement>, content: AnyElement) -> AnyElement {
    view()
        .w_full()
        .flex_col()
        .gap_2()
        .child(section_head(t(widget_title(id)), None, controls))
        .child(content)
        .into_element()
}

fn widget(
    w: &HomeWidget,
    id: &'static str,
    controls: Option<AnyElement>,
    notes_view: Signal<bool>,
) -> AnyElement {
    match id {
        "continue-reading" => section(id, controls, continue_threads().into_element()),
        "recents" => {
            let count = usize::try_from(w.count.unwrap_or(RECENTS_DEFAULT)).unwrap_or(5);
            section(id, controls, thread_history(count).into_element())
        }
        "bookmarks" => bookmarks_preview(shelf(), controls).into_element(),
        "notes" => notes_preview(move || notes_view.set(true), controls).into_element(),
        "most-read" => section(
            id,
            controls,
            view()
                .w_full()
                .flex_col()
                .gap_4()
                .child(reading_insights())
                .child(reading_goals())
                .into_element(),
        ),
        "daily-ayah" => section(id, controls, daily_widget().into_element()),
        _ => cards_section(controls).into_element(),
    }
}

/// The visible widgets, in the layout's order.
pub(super) fn widget_column(
    data: Signal<HomeData>,
    editing: Signal<bool>,
    notes_view: Signal<bool>,
) -> impl IntoElement {
    // Only a layout change rebuilds the column (not a card edit).
    let layout = computed(move || data.with(|d| d.layout.clone()));
    dynamic(move || {
        let layout = layout.get();
        let editing_now = editing.get();
        let last = layout.len().saturating_sub(1);
        view()
            .w_full()
            .flex_col()
            .gap_6()
            .children(
                layout
                    .iter()
                    .enumerate()
                    .filter(|(_, w)| w.visible)
                    .filter_map(|(index, w)| {
                        let id = known(&w.id)?;
                        let controls = editing_now.then(|| edit_controls(id, index, last));
                        Some(widget(w, id, controls, notes_view))
                    }),
            )
            .into_element()
    })
}
