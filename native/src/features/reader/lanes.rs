//! Translation lanes under a verse (PARITY C7): web `StackedLanes.svelte`
//! and `StackedLaneSettings.svelte`. One accent edge per lane, the text in
//! its declared direction, the credit after it; commentary (tafsir) as a
//! muted block; a lane that failed to read says so; side by side on wide
//! windows when the layout asks for it. Text is verbatim from the source.

use eq_core::{
    i18n::keys,
    quran::{catalogue, view::text_marks::parse_transliteration_segments},
};
use nsh_core::LineHeight;
use nsh_core::element::{AnyElement, Text, View, WritingDirection};
use nsh_core::prelude::*;

use super::model::LaneText;
use crate::{
    stores::{
        locale::{t, t_args, tr},
        reader::{ReaderStore, TranslationFamily},
        translations::{LANE_STEP_MAX, LANE_STEP_MIN, LaneLayout, StackStore},
    },
    ui::{
        button::{IconButtonSize, IconButtonVariant, icon_button_with},
        icons::lucide,
        tokens,
    },
};

/// Side-by-side lanes need room (`min-width: 768px`).
const WIDE: f32 = 768.0;

/// A lane row: its text, or the failure note.
enum Lane {
    Text(LaneText),
    Error(String),
}

impl Lane {
    fn source_id(&self) -> &str {
        match self {
            Lane::Text(l) => &l.source_id,
            Lane::Error(id) => id,
        }
    }
}

/// `laneCredit`: the translator, then the work when named differently.
fn lane_credit(id: &str) -> String {
    let Some(t) = catalogue::translation(id) else {
        return id.to_owned();
    };
    let who = t.translator.clone().unwrap_or_else(|| t.name.clone());
    if t.name.trim().to_lowercase() == who.trim().to_lowercase() {
        return who;
    }
    format!("{who} ({})", t.name)
}

fn family(prefs: ReaderStore, rtl: bool) -> SharedString {
    if rtl {
        return "Noto Naskh Arabic".into();
    }
    match prefs.translation_family() {
        TranslationFamily::Sans => "Onest, sans-serif".into(),
        TranslationFamily::Serif => "serif".into(),
    }
}

fn direction(rtl: bool) -> WritingDirection {
    if rtl {
        return WritingDirection::Rtl;
    }
    WritingDirection::Ltr
}

/// The lane's body: verbatim text, its transliteration marks drawn as
/// underline / bold spans, or the empty-verse note.
fn lane_body(lane: &LaneText, size: impl Fn() -> f32 + 'static, prefs: ReaderStore) -> AnyElement {
    let rtl = lane.rtl;
    let line = if rtl { 2.05 } else { 1.75 };
    if lane.text.trim().is_empty() {
        let who = catalogue::translation(&lane.source_id)
            .map_or_else(|| lane.name.clone(), |t| t.name.clone());
        return text(t_args(keys::READER_TRANSLATION_EMPTY_VERSE, move || {
            vec![("translator", who.clone().into())]
        }))
        .italic()
        .text_size(move || px(size() * 0.9))
        .text_color(tokens::muted_text)
        .into_element();
    }
    let mut body = text("")
        .writing_direction(direction(rtl))
        .text_size(move || px(size()))
        .line_height(LineHeight::Multiple(line))
        .font_family(move || family(prefs, rtl))
        .text_color(tokens::translation_foreground);
    for segment in parse_transliteration_segments(&lane.text) {
        let mut span = text(segment.text);
        if segment.underline {
            span = span.underline();
        }
        if segment.strong {
            span = span.font_weight(FontWeight::BOLD);
        }
        body = body.child(span);
    }
    body.into_element()
}

fn lane_view(lane: &Lane, prefs: ReaderStore, stack: StackStore) -> AnyElement {
    let id = lane.source_id().to_owned();
    let scale_id = id.clone();
    let rtl = match lane {
        Lane::Text(l) => l.rtl,
        Lane::Error(_) => false,
    };
    let size = move || {
        let base = prefs.translation_size() * stack.lane_scale(&scale_id);
        if rtl { base * 1.2 } else { base }
    };
    let tafsir = catalogue::translation(&id).is_some_and(|t| t.is_tafsir());
    let frame = view()
        .gap_1()
        .border_s(px(2.0))
        .border_s_color(move || {
            if tafsir {
                tokens::foreground_secondary()
            } else {
                nsh_base::theme().primary
            }
        })
        .ps_3()
        .when(tafsir, |v| v.bg(tokens::background_subtle).py_2());
    match lane {
        Lane::Error(_) => frame
            .child(
                text(t(keys::READER_STACKED_ERROR))
                    .text_sm()
                    .text_color(tokens::muted_text),
            )
            .into_element(),
        Lane::Text(l) => {
            let credit = if tafsir {
                format!(
                    "— {} ({})",
                    lane_credit(&id),
                    tr(keys::READER_COMMENTARY_LABEL)
                )
            } else {
                format!("— {}", lane_credit(&id))
            };
            frame
                .child(lane_body(l, size, prefs))
                .child(
                    text(credit)
                        .writing_direction(direction(rtl))
                        .text_xs()
                        .text_color(tokens::muted_text),
                )
                .into_element()
        }
    }
}

/// The lanes of one verse, in route order (`order`: the route's own
/// translation first, then the stack); `failed` lanes show their note.
pub fn stacked_lanes(
    lanes: &[LaneText],
    failed: &[String],
    order: &[String],
    prefs: ReaderStore,
) -> AnyElement {
    let stack = StackStore::get();
    let mut rows: Vec<Lane> = lanes.iter().cloned().map(Lane::Text).collect();
    rows.extend(
        failed
            .iter()
            .filter(|id| !lanes.iter().any(|l| l.source_id == **id))
            .cloned()
            .map(Lane::Error),
    );
    let rank = |id: &str| order.iter().position(|o| o == id).unwrap_or(order.len());
    rows.sort_by_key(|r| rank(r.source_id()));
    if rows.is_empty() {
        return view().into_element();
    }
    let rows = std::rc::Rc::new(rows);
    dynamic(move || {
        let parallel =
            stack.layout() == LaneLayout::Parallel && window().width.0 >= WIDE && rows.len() > 1;
        let rows = rows.clone();
        untracked(move || {
            let lanes: Vec<AnyElement> = rows
                .iter()
                .map(|r| {
                    let v = lane_view(r, prefs, stack);
                    if parallel {
                        return view().flex_1().min_w(px(0.0)).child(v).into_element();
                    }
                    v
                })
                .collect();
            if parallel {
                return view()
                    .w_full()
                    .flex_row()
                    .items_start()
                    .gap_5()
                    .children(lanes)
                    .into_element();
            }
            view().w_full().gap_3().children(lanes).into_element()
        })
    })
    .into_element()
}

const MINUS: &str = lucide!(r#"<path d="M5 12h14"/>"#);
const PLUS: &str = lucide!(r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#);

/// One setting as a form row: its label leading, its control trailing,
/// on one line at the row height of the target (44 touch, 32 pointer).
pub fn setting_row(label: impl IntoReactive<SharedString>, control: impl IntoElement) -> View {
    view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .min_h(px(if is_desktop() { 32.0 } else { 44.0 }))
        .child(
            text(label)
                .flex_1()
                .min_w(px(0.0))
                .number_of_lines(2)
                .text_sm()
                .text_color(move || nsh_base::theme().foreground),
        )
        .child(control)
}

/// A size stepper: minus, the value, plus. `value` reads the current size
/// as shown; the buttons grey out at the ends of the range.
pub struct Stepper<V, S, G> {
    pub value: V,
    /// What screen readers hear for minus and plus.
    pub smaller: Box<dyn Fn() -> SharedString>,
    pub larger: Box<dyn Fn() -> SharedString>,
    pub can_shrink: S,
    pub can_grow: G,
}

impl<V, S, G> Stepper<V, S, G>
where
    V: Fn() -> SharedString + 'static,
    S: Fn() -> bool + 'static,
    G: Fn() -> bool + 'static,
{
    /// The control; `step(true)` grows, `step(false)` shrinks. `value_el`
    /// lets the caller decorate the value (a pulse as it changes).
    pub fn view(
        self,
        step: impl Fn(bool) + Copy + 'static,
        value_el: impl FnOnce(Text) -> Text,
    ) -> View {
        let Stepper {
            value,
            smaller,
            larger,
            can_shrink,
            can_grow,
        } = self;
        view()
            .flex_row()
            .items_center()
            .gap_1()
            .flex_shrink_0()
            .child(
                icon_button_with(
                    MINUS,
                    "",
                    IconButtonVariant::Secondary,
                    IconButtonSize::Small,
                    move || step(false),
                )
                .accessibility_label(move || Some(smaller()))
                .disabled(move || !can_shrink()),
            )
            .child(value_el(
                text(value)
                    .tabular_nums()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .min_w(px(40.0))
                    .text_center()
                    .text_color(move || nsh_base::theme().foreground),
            ))
            .child(
                icon_button_with(
                    PLUS,
                    "",
                    IconButtonVariant::Secondary,
                    IconButtonSize::Small,
                    move || step(true),
                )
                .accessibility_label(move || Some(larger()))
                .disabled(move || !can_grow()),
            )
    }
}

/// A segmented choice made again on a locale switch (the segments' names
/// are fixed when made).
fn choice<T: Copy + PartialEq + 'static>(
    options: &'static [(T, eq_core::i18n::Key)],
    spoken: eq_core::i18n::Key,
    current: impl Fn() -> T + Copy + 'static,
    set: impl Fn(T) + Copy + 'static,
) -> AnyElement {
    dynamic(move || {
        let _ = crate::stores::locale::locale();
        crate::ui::native::segmented(
            options
                .iter()
                .map(|(_, key)| (SharedString::from(tr(*key)), tr(*key)))
                .collect(),
            tr(spoken),
            move || {
                options
                    .iter()
                    .position(|(v, _)| *v == current())
                    .unwrap_or(0)
            },
            move |at| {
                if let Some((v, _)) = options.get(at) {
                    set(*v);
                }
            },
        )
    })
    .into_element()
}

const LAYOUTS: &[(LaneLayout, eq_core::i18n::Key)] = &[
    (LaneLayout::Stacked, keys::READER_LANES_LAYOUT_STACKED),
    (LaneLayout::Parallel, keys::READER_LANES_LAYOUT_PARALLEL),
];

const FAMILIES: &[(TranslationFamily, eq_core::i18n::Key)] = &[
    (TranslationFamily::Sans, keys::SETTINGS_READING_FONT_SANS),
    (TranslationFamily::Serif, keys::SETTINGS_READING_FONT_SERIF),
];

/// Lane display controls (`StackedLaneSettings`) as form rows: the
/// translation size and face, stacked or side by side (only where the
/// window is wide enough to show it), then a size per lane.
pub fn lane_settings(stack: StackStore, prefs: ReaderStore) -> AnyElement {
    let lane_rows: Vec<AnyElement> = stack
        .ids()
        .into_iter()
        .map(|id| {
            let name = catalogue::translation(&id).map_or_else(|| id.clone(), |t| t.name.clone());
            let (a, b, c) = (id.clone(), id.clone(), id.clone());
            let d: &'static str = catalogue::translation(&id).map_or("", |t| t.id.as_str());
            let (n1, n2) = (name.clone(), name.clone());
            let size = Stepper {
                value: move || SharedString::from(format!("{:.0}%", stack.lane_scale(&a) * 100.0)),
                smaller: Box::new(t_args(keys::READER_LANES_TEXT_SMALLER, move || {
                    vec![("name", n1.clone().into())]
                })),
                larger: Box::new(t_args(keys::READER_LANES_TEXT_LARGER, move || {
                    vec![("name", n2.clone().into())]
                })),
                can_shrink: move || stack.lane_step(&b) > LANE_STEP_MIN,
                can_grow: move || stack.lane_step(&c) < LANE_STEP_MAX,
            }
            .view(
                move |grow| stack.step_lane(&d, if grow { 1 } else { -1 }),
                |t| t,
            );
            setting_row(name, size).into_element()
        })
        .collect();
    let translation_size = Stepper {
        value: move || SharedString::from(format!("{:.0}", prefs.translation_size())),
        smaller: Box::new(t(keys::NATIVE_READER_SMALLER_TRANSLATION)),
        larger: Box::new(t(keys::NATIVE_READER_LARGER_TRANSLATION)),
        can_shrink: move || prefs.translation_size() > crate::stores::reader::TRANSLATION_FONT_MIN,
        can_grow: move || prefs.translation_size() < crate::stores::reader::TRANSLATION_FONT_MAX,
    }
    .view(
        move |grow| {
            if grow {
                prefs.grow_translation();
            } else {
                prefs.shrink_translation();
            }
        },
        |t| t,
    );
    // The caller titles the block (a section heading of its list).
    view()
        .w_full()
        .gap_1()
        .child(setting_row(
            t(keys::SETTINGS_READING_TRANSLATION_SIZE),
            translation_size,
        ))
        .child(setting_row(
            t(keys::SETTINGS_READING_TRANSLATION_FONT),
            choice(
                FAMILIES,
                keys::SETTINGS_READING_TRANSLATION_FONT,
                move || prefs.translation_family(),
                move |f| prefs.set_translation_family(f),
            ),
        ))
        // Side by side needs room; a phone never shows it.
        .child(when(
            move || window().width.0 >= WIDE,
            move || {
                setting_row(
                    t(keys::READER_LANES_LAYOUT_LABEL),
                    choice(
                        LAYOUTS,
                        keys::READER_LANES_LAYOUT_LABEL,
                        move || stack.layout(),
                        move |l| stack.set_layout(l),
                    ),
                )
                .into_element()
            },
        ))
        .children(lane_rows)
        .into_element()
}
