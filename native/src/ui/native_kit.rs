use nsh_base::{Date, theme};
use nsh_core::{JsonValue, color::Rgba, element::NativeEvent, prelude::*};

use crate::ui::button::{ButtonSize, ButtonVariant, button_with};
use crate::ui::{controls, field, pickers, select, tabs, text};

pub const SLIDER: &str = "eq.kit-slider";
pub const CHECKBOX: &str = "eq.kit-checkbox";
pub const RADIO: &str = "eq.kit-radio";
pub const POPUP: &str = "eq.kit-popup";
pub const STEPPER: &str = "eq.kit-stepper";
pub const PROGRESS: &str = "eq.kit-progress";
pub const SPINNER: &str = "eq.kit-spinner";
pub const DATE: &str = "eq.kit-date";
pub const COLOR: &str = "eq.kit-color";
pub const TEXT: &str = "eq.kit-text";
pub const SEARCH: &str = "eq.kit-search";
pub const TABS: &str = "eq.kit-tabs";
pub const GLASS_BUTTON: &str = "eq.kit-glass-button";
pub const GLASS_BAR: &str = "eq.kit-glass-bar";
pub const MATERIAL: &str = "eq.kit-material";
pub const MENU: &str = "eq.kit-menu";

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const ICON_BUTTON: f64 = 32.0;

pub fn on_macos() -> bool {
    cfg!(target_os = "macos") && os() == nsh_core::platform::Os::MacOs
}

pub fn on_ios() -> bool {
    cfg!(target_os = "ios") && os() == nsh_core::platform::Os::Ios
}

fn rgb_of(color: Hsla) -> JsonValue {
    let c = Rgba::from(color);
    JsonValue::from(vec![f64::from(c.r), f64::from(c.g), f64::from(c.b)])
}

pub fn tint_of(c: AdaptiveColor) -> JsonValue {
    rgb_of(if dark() { c.dark } else { c.light })
}

fn accent() -> JsonValue {
    let primary = theme().primary;
    rgb_of(if dark() { primary.dark } else { primary.light })
}

fn number(value: f64) -> JsonValue {
    serde_json::Number::from_f64(value).map_or(JsonValue::Null, JsonValue::Number)
}

fn epoch_of(date: Option<Date>) -> JsonValue {
    date.and_then(|d| d.start())
        .and_then(|d| d.and_hms_opt(12, 0, 0))
        .map_or(JsonValue::Null, |d| number(d.and_utc().timestamp() as f64))
}

fn date_of(epoch: f64) -> Option<Date> {
    chrono::DateTime::from_timestamp(epoch as i64, 0).map(|d| Date::from(d.date_naive()))
}

pub fn native_slider(value: Signal<f64>, min: f64, max: f64) -> AnyElement {
    if !(on_macos() || on_ios()) {
        return view()
            .w_full()
            .child(controls::slider(value, min, max))
            .into_element();
    }
    nsh_core::element::native(SLIDER)
        .prop("min", number(min))
        .prop("max", number(max))
        .prop("value", move || number(value.get()))
        .prop("tint", accent)
        .on_native_event(move |e: &NativeEvent| {
            if let Some(v) = e.data["value"].as_f64() {
                value.set(v);
            }
        })
        .w_full()
        .into_element()
}

pub fn native_checkbox(label: &'static str, on: Signal<bool>) -> AnyElement {
    if !on_macos() {
        return controls::checkbox_row(label, on).into_element();
    }
    nsh_core::element::native(CHECKBOX)
        .prop("title", JsonValue::from(label))
        .prop("on", move || JsonValue::from(on.get()))
        .on_native_event(move |e: &NativeEvent| {
            if let Some(next) = e.data["on"].as_bool() {
                on.set(next);
            }
        })
        .self_start()
        .into_element()
}

pub fn native_radio_group(
    options: &'static [&'static str],
    value: Signal<SharedString>,
) -> AnyElement {
    if !on_macos() {
        return controls::radio_group_control(options, value).into_element();
    }
    nsh_core::element::native(RADIO)
        .prop("items", JsonValue::from(options.to_vec()))
        .prop("selected", move || {
            let picked = value.get();
            JsonValue::from(
                options
                    .iter()
                    .position(|o| *o == picked.as_ref())
                    .map_or(-1, |at| at as i64),
            )
        })
        .on_native_event(move |e: &NativeEvent| {
            if let Some(o) = e.data["index"]
                .as_u64()
                .and_then(|at| options.get(at as usize))
            {
                value.set(SharedString::from(*o));
            }
        })
        .self_start()
        .into_element()
}

pub fn native_popup(
    name: &'static str,
    options: &'static [&'static str],
    value: Signal<Option<SharedString>>,
) -> AnyElement {
    if !(on_macos() || on_ios()) {
        let items = options.iter().map(|o| select::choice(o, o)).collect();
        return select::select_field(name, items, value, "Choose").into_element();
    }
    nsh_core::element::native(POPUP)
        .prop("items", JsonValue::from(options.to_vec()))
        .prop("selected", move || {
            let picked = value.get();
            JsonValue::from(
                options
                    .iter()
                    .position(|o| Some(*o) == picked.as_deref())
                    .map_or(0, |at| at as i64),
            )
        })
        .prop("tint", accent)
        .on_native_event(move |e: &NativeEvent| {
            if let Some(o) = e.data["index"]
                .as_u64()
                .and_then(|at| options.get(at as usize))
            {
                value.set(Some(SharedString::from(*o)));
            }
        })
        .self_start()
        .into_element()
}

pub fn native_stepper(value: Signal<f64>, min: f64, max: f64, step: f64) -> AnyElement {
    if !(on_macos() || on_ios()) {
        let nudge = move |by: f64| value.set((value.get() + by).clamp(min, max));
        return view()
            .flex_row()
            .gap_1()
            .child(button_with(
                "−",
                ButtonVariant::Outline,
                ButtonSize::Small,
                false,
                Some("Decrease"),
                move || nudge(-step),
            ))
            .child(button_with(
                "+",
                ButtonVariant::Outline,
                ButtonSize::Small,
                false,
                Some("Increase"),
                move || nudge(step),
            ))
            .into_element();
    }
    nsh_core::element::native(STEPPER)
        .prop("min", number(min))
        .prop("max", number(max))
        .prop("step", number(step))
        .prop("value", move || number(value.get()))
        .prop("tint", accent)
        .on_native_event(move |e: &NativeEvent| {
            if let Some(v) = e.data["value"].as_f64() {
                value.set(v);
            }
        })
        .self_start()
        .into_element()
}

pub fn native_progress(value: impl Fn() -> f64 + Copy + 'static) -> AnyElement {
    if !(on_macos() || on_ios()) {
        return controls::progress(move || (value() * 100.0) as f32).into_element();
    }
    nsh_core::element::native(PROGRESS)
        .prop("value", move || number(value()))
        .prop("tint", accent)
        .w_full()
        .into_element()
}

pub fn native_spinner() -> AnyElement {
    if !(on_macos() || on_ios()) {
        return controls::progress_indeterminate().into_element();
    }
    nsh_core::element::native(SPINNER)
        .self_start()
        .into_element()
}

pub fn native_date(value: Signal<Option<Date>>, calendar: bool) -> AnyElement {
    if !(on_macos() || on_ios()) {
        return if calendar {
            pickers::calendar_of(value).into_element()
        } else {
            pickers::date_picker_of("Date", value, "Pick a date").into_element()
        };
    }
    nsh_core::element::native(DATE)
        .prop(
            "style",
            JsonValue::from(if calendar { "calendar" } else { "compact" }),
        )
        .prop("value", move || epoch_of(value.get()))
        .prop("tint", accent)
        .on_native_event(move |e: &NativeEvent| {
            if let Some(epoch) = e.data["value"].as_f64() {
                value.set(date_of(epoch));
            }
        })
        .self_start()
        .into_element()
}

pub fn native_color_well(value: Signal<Hsla>) -> AnyElement {
    if !(on_macos() || on_ios()) {
        return crate::ui::color::color_picker_of(value, |_| {}).into_element();
    }
    nsh_core::element::native(COLOR)
        .prop("color", move || rgb_of(value.get()))
        .on_native_event(move |e: &NativeEvent| {
            let c = &e.data["rgb"];
            if let (Some(r), Some(g), Some(b)) = (c[0].as_f64(), c[1].as_f64(), c[2].as_f64()) {
                value.set(Hsla::from(Rgba {
                    r: r as f32,
                    g: g as f32,
                    b: b as f32,
                    a: 1.0,
                }));
            }
        })
        .self_start()
        .into_element()
}

pub fn native_text_field(
    value: Signal<String>,
    placeholder: &'static str,
    search: bool,
) -> AnyElement {
    if !(on_macos() || on_ios()) {
        return field::text_field(value, placeholder).into_element();
    }
    let typed = std::rc::Rc::new(std::cell::RefCell::new(value.get_untracked()));
    let shown = signal(value.get_untracked());
    {
        let typed = typed.clone();
        effect(move || {
            let next = value.get();
            if *typed.borrow() != next {
                shown.set(next);
            }
        });
    }
    nsh_core::element::native(if search { SEARCH } else { TEXT })
        .prop("placeholder", JsonValue::from(placeholder))
        .prop("text", move || JsonValue::from(shown.get()))
        .prop("tint", accent)
        .on_native_event(move |e: &NativeEvent| {
            if let Some(next) = e.data["text"].as_str() {
                *typed.borrow_mut() = next.to_owned();
                if next != value.get_untracked() {
                    value.set(next.to_owned());
                }
            }
        })
        .w_full()
        .into_element()
}

pub fn popup_choice(
    items: Vec<(SharedString, bool)>,
    selected: impl Fn() -> usize + 'static,
    on_select: impl Fn(usize) + 'static,
    fallback: impl FnOnce() -> AnyElement,
) -> AnyElement {
    if !(on_macos() || on_ios()) {
        return fallback();
    }
    let names: Vec<String> = items.iter().map(|(l, _)| l.to_string()).collect();
    let disabled: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, (_, on))| !on)
        .map(|(at, _)| at)
        .collect();
    nsh_core::element::native(POPUP)
        .prop("items", JsonValue::from(names))
        .prop("disabled", JsonValue::from(disabled))
        .prop("selected", move || JsonValue::from(selected()))
        .prop("tint", accent)
        .on_native_event(move |e: &NativeEvent| {
            if let Some(at) = e.data["index"].as_u64() {
                on_select(at as usize);
            }
        })
        .self_start()
        .into_element()
}

pub fn native_tabs(
    labels: &'static [&'static str],
    bodies: &'static [&'static str],
    selected: Signal<usize>,
) -> AnyElement {
    let body = move || {
        view().p_3().child(text::body(move || {
            SharedString::from(*bodies.get(selected.get()).unwrap_or(&""))
        }))
    };
    if on_ios() {
        return view()
            .flex_col()
            .gap_2()
            .child(crate::ui::native::native_segmented(labels, selected))
            .child(body())
            .into_element();
    }
    if !on_macos() {
        return view()
            .flex_col()
            .gap_2()
            .child(tabs::tab_bar(
                move || selected.get(),
                labels,
                move |at| selected.set(at),
            ))
            .child(body())
            .into_element();
    }
    nsh_core::element::native(TABS)
        .prop("items", JsonValue::from(labels.to_vec()))
        .prop("bodies", JsonValue::from(bodies.to_vec()))
        .prop("selected", move || JsonValue::from(selected.get()))
        .on_native_event(move |e: &NativeEvent| {
            if let Some(at) = e.data["index"].as_u64()
                && selected.get() != at as usize
            {
                selected.set(at as usize);
            }
        })
        .w_full()
        .h(px(150.0))
        .into_element()
}

pub fn native_glass_button(
    title: &'static str,
    symbol: Option<&'static str>,
    prominent: bool,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    if !(on_macos() || on_ios()) {
        let variant = if prominent {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Outline
        };
        return button_with(title, variant, ButtonSize::Medium, false, None, on_press)
            .into_element();
    }
    nsh_core::element::native(GLASS_BUTTON)
        .prop("title", JsonValue::from(title))
        .prop("symbol", JsonValue::from(symbol.unwrap_or_default()))
        .prop(
            "style",
            JsonValue::from(if prominent { "prominent" } else { "regular" }),
        )
        .prop("tint", accent)
        .on_native_event(move |e: &NativeEvent| {
            if e.data["index"].is_number() {
                on_press();
            }
        })
        .self_start()
        .into_element()
}

pub fn native_icon_button(
    symbol: &'static str,
    svg: &'static str,
    label: &'static str,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    if !(on_macos() || on_ios()) {
        return crate::ui::button::icon_svg_button(svg, label, on_press).into_element();
    }
    nsh_core::element::native(GLASS_BUTTON)
        .prop("title", JsonValue::from(""))
        .prop("symbol", JsonValue::from(symbol))
        .prop("text", JsonValue::from(label))
        .prop("style", JsonValue::from("regular"))
        .on_native_event(move |e: &NativeEvent| {
            if e.data["index"].is_number() {
                on_press();
            }
        })
        .into_element()
}

pub fn native_material(material: &'static str) -> Option<AnyElement> {
    if !on_macos() {
        return None;
    }
    Some(
        nsh_core::element::native(MATERIAL)
            .prop("style", JsonValue::from(material))
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .bottom_0()
            .into_element(),
    )
}

pub fn native_glass_bar(
    symbols: &'static [&'static str],
    labels: &'static [&'static str],
    clear: bool,
    on_press: impl Fn(usize) + 'static,
) -> AnyElement {
    if !(on_macos() || on_ios()) {
        let on_press = std::rc::Rc::new(on_press);
        return view()
            .flex_row()
            .self_start()
            .gap_1()
            .p_1()
            .rounded_full()
            .glass_effect(nsh_core::GlassEffect::Clear)
            .backdrop_blur(px(30.0))
            .bg(move || theme().card.opacity(0.45))
            .border_1()
            .border_color(move || theme().border.opacity(0.5))
            .children(labels.iter().enumerate().map(|(at, label)| {
                let on_press = on_press.clone();
                button_with(
                    *label,
                    ButtonVariant::Ghost,
                    ButtonSize::Small,
                    false,
                    None,
                    move || on_press(at),
                )
            }))
            .into_element();
    }
    nsh_core::element::native(GLASS_BAR)
        .prop("items", JsonValue::from(symbols.to_vec()))
        .prop("bodies", JsonValue::from(labels.to_vec()))
        .prop(
            "style",
            JsonValue::from(if clear { "clear" } else { "regular" }),
        )
        .on_native_event(move |e: &NativeEvent| {
            if let Some(at) = e.data["index"].as_u64() {
                on_press(at as usize);
            }
        })
        .self_start()
        .into_element()
}

pub fn native_alert(
    title: &'static str,
    message: &'static str,
    actions: &'static [&'static str],
    destructive: Option<&'static str>,
    sheet: bool,
    on_choice: impl Fn(Option<&'static str>) + 'static,
) {
    spawn(async move {
        let mut dialog = nsh_base::alert_dialog()
            .title(title)
            .description(message)
            .cancel("cancel", "Cancel");
        for action in actions {
            dialog = dialog.action(*action, *action);
        }
        if let Some(label) = destructive {
            dialog = dialog.destructive(label, label);
        }
        if sheet {
            dialog = dialog.action_sheet();
        }
        let answer = dialog.show().await.ok().and_then(|r| r.action);
        let chosen = answer.and_then(|id| {
            actions
                .iter()
                .chain(destructive.iter())
                .find(|a| **a == id.as_ref())
                .copied()
        });
        on_choice(chosen);
    });
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
#[derive(Default)]
struct Props {
    title: String,
    items: Vec<String>,
    bodies: Vec<String>,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    selected: isize,
    on: bool,
    text: String,
    placeholder: String,
    style: String,
    symbol: String,
    tint: Option<[f64; 3]>,
    color: Option<[f64; 3]>,
    has_date: bool,
    disabled: Vec<usize>,
    destructive: Vec<usize>,
    checked: Vec<usize>,
    children: Vec<(Vec<String>, Vec<usize>)>,
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
fn rgb(value: Option<&JsonValue>) -> Option<[f64; 3]> {
    let list = value?.as_array()?;
    Some([
        list.first()?.as_f64()?,
        list.get(1)?.as_f64()?,
        list.get(2)?.as_f64()?,
    ])
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
fn strings(value: Option<&JsonValue>) -> Vec<String> {
    value
        .and_then(JsonValue::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|i| i.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
fn indexes(value: Option<&JsonValue>) -> Vec<usize> {
    value
        .and_then(JsonValue::as_array)
        .map(|v| {
            v.iter()
                .filter_map(|i| i.as_u64().map(|i| i as usize))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
impl Props {
    fn new() -> Self {
        Props {
            max: 1.0,
            step: 1.0,
            selected: -1,
            ..Props::default()
        }
    }

    fn take(&mut self, name: &str, value: Option<&JsonValue>) -> bool {
        let text = || {
            value
                .and_then(JsonValue::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let num = || value.and_then(JsonValue::as_f64);
        match name {
            "title" => self.title = text(),
            "text" => self.text = text(),
            "placeholder" => self.placeholder = text(),
            "style" => self.style = text(),
            "symbol" => self.symbol = text(),
            "items" => self.items = strings(value),
            "bodies" => self.bodies = strings(value),
            "value" => {
                self.has_date = num().is_some();
                self.value = num().unwrap_or_default();
            }
            "min" => self.min = num().unwrap_or_default(),
            "max" => self.max = num().unwrap_or(1.0),
            "step" => self.step = num().unwrap_or(1.0),
            "selected" => self.selected = value.and_then(JsonValue::as_i64).unwrap_or(-1) as isize,
            "on" => self.on = value.and_then(JsonValue::as_bool).unwrap_or_default(),
            "tint" => self.tint = rgb(value),
            "color" => self.color = rgb(value),
            "disabled" => self.disabled = indexes(value),
            "destructive" => self.destructive = indexes(value),
            "checked" => self.checked = indexes(value),
            "children" => {
                self.children = value
                    .and_then(JsonValue::as_array)
                    .map(|v| {
                        v.iter()
                            .map(|c| (strings(c.get("items")), indexes(c.get("checked"))))
                            .collect()
                    })
                    .unwrap_or_default();
            }
            _ => return false,
        }
        true
    }
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Slider,
    Checkbox,
    Radio,
    Popup,
    Stepper,
    Progress,
    Spinner,
    Date,
    Color,
    Text,
    Search,
    Tabs,
    GlassButton,
    GlassBar,
    Material,
    Menu,
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
const KINDS: [(&str, Kind); 16] = [
    (SLIDER, Kind::Slider),
    (CHECKBOX, Kind::Checkbox),
    (RADIO, Kind::Radio),
    (POPUP, Kind::Popup),
    (STEPPER, Kind::Stepper),
    (PROGRESS, Kind::Progress),
    (SPINNER, Kind::Spinner),
    (DATE, Kind::Date),
    (COLOR, Kind::Color),
    (TEXT, Kind::Text),
    (SEARCH, Kind::Search),
    (TABS, Kind::Tabs),
    (GLASS_BUTTON, Kind::GlassButton),
    (GLASS_BAR, Kind::GlassBar),
    (MATERIAL, Kind::Material),
    (MENU, Kind::Menu),
];

#[cfg(target_os = "macos")]
pub use macos::register as register_macos;

#[cfg(target_os = "ios")]
pub use ios::register as register_ios;

#[cfg(target_os = "macos")]
mod macos {
    use std::{
        ffi::{CStr, CString, c_char},
        rc::Rc,
    };

    use nsh_core::JsonValue;
    use nsh_platform_macos::{
        ComponentContext, Components, NativeComponent,
        objc2::{
            DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
            rc::Retained,
            runtime::{AnyClass, AnyObject, NSObject},
            sel,
        },
        objc2_app_kit::NSView,
        objc2_foundation::{NSPoint, NSRect, NSSize},
    };

    use super::{KINDS, Kind, Props};

    struct Ivars {
        kind: Kind,
        context: ComponentContext,
    }

    define_class!(
        // SAFETY: NSObject has no subclassing requirements; the target only
        // reads its control and forwards to the component's context.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "NshStarterKitTarget"]
        #[ivars = Ivars]
        struct Target;

        impl Target {
            #[unsafe(method(act:))]
            fn act(&self, sender: &AnyObject) {
                let ivars = self.ivars();
                // SAFETY: each read is the documented getter of the control
                // `kind` made, `sender` being that control.
                let data = unsafe {
                    match ivars.kind {
                        Kind::Slider | Kind::Stepper => {
                            let v: f64 = msg_send![sender, doubleValue];
                            serde_json::json!({ "value": v })
                        }
                        Kind::Checkbox => {
                            let state: isize = msg_send![sender, state];
                            serde_json::json!({ "on": state == 1 })
                        }
                        Kind::Radio | Kind::GlassButton | Kind::GlassBar => {
                            let tag: isize = msg_send![sender, tag];
                            serde_json::json!({ "index": tag })
                        }
                        Kind::Popup => {
                            let at: isize = msg_send![sender, indexOfSelectedItem];
                            serde_json::json!({ "index": at })
                        }
                        Kind::Date => {
                            let date: Option<Retained<AnyObject>> = msg_send![sender, dateValue];
                            let Some(date) = date else { return };
                            let v: f64 = msg_send![&*date, timeIntervalSince1970];
                            serde_json::json!({ "value": v })
                        }
                        Kind::Color => {
                            let color: Retained<AnyObject> = msg_send![sender, color];
                            let space: Retained<AnyObject> =
                                msg_send![class(c"NSColorSpace"), sRGBColorSpace];
                            let srgb: Option<Retained<AnyObject>> =
                                msg_send![&*color, colorUsingColorSpace: &*space];
                            let Some(c) = srgb else { return };
                            let r: f64 = msg_send![&*c, redComponent];
                            let g: f64 = msg_send![&*c, greenComponent];
                            let b: f64 = msg_send![&*c, blueComponent];
                            serde_json::json!({ "rgb": [r, g, b] })
                        }
                        Kind::Text | Kind::Search => {
                            serde_json::json!({ "text": string_value(sender) })
                        }
                        Kind::Tabs => {
                            let at: isize = msg_send![sender, selectedSegment];
                            serde_json::json!({ "index": at })
                        }
                        Kind::Progress | Kind::Spinner | Kind::Material | Kind::Menu => return,
                    }
                };
                ivars.context.emit("change", data);
            }

            #[unsafe(method(controlTextDidChange:))]
            fn text_changed(&self, note: &AnyObject) {
                // SAFETY: NSNotification's `object`, here the text field.
                let field: Option<Retained<AnyObject>> = unsafe { msg_send![note, object] };
                if let Some(field) = field {
                    let text = unsafe { string_value(&field) };
                    self.ivars()
                        .context
                        .emit("change", serde_json::json!({ "text": text }));
                }
            }
        }
    );

    impl Target {
        fn new(mtm: MainThreadMarker, kind: Kind, context: ComponentContext) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(Ivars { kind, context });
            // SAFETY: NSObject's designated initializer.
            unsafe { msg_send![super(this), init] }
        }
    }

    fn class(name: &CStr) -> &'static AnyClass {
        AnyClass::get(name).expect("an AppKit class")
    }

    fn ns_string(text: &str) -> Retained<AnyObject> {
        let text = CString::new(text.replace('\0', "")).unwrap_or_default();
        // SAFETY: NSString's documented factory, with a NUL-terminated
        // UTF-8 buffer that outlives the call.
        unsafe { msg_send![class(c"NSString"), stringWithUTF8String: text.as_ptr()] }
    }

    /// # Safety
    /// `control` answers `stringValue`.
    unsafe fn string_value(control: &AnyObject) -> String {
        // SAFETY: the caller's promise, then NSString's `UTF8String`.
        unsafe {
            let s: Option<Retained<AnyObject>> = msg_send![control, stringValue];
            let Some(s) = s else {
                return String::new();
            };
            let p: *const c_char = msg_send![&*s, UTF8String];
            if p.is_null() {
                String::new()
            } else {
                CStr::from_ptr(p).to_string_lossy().into_owned()
            }
        }
    }

    fn color([r, g, b]: [f64; 3]) -> Retained<AnyObject> {
        // SAFETY: NSColor's documented factory.
        unsafe {
            msg_send![
                class(c"NSColor"),
                colorWithSRGBRed: r,
                green: g,
                blue: b,
                alpha: 1.0_f64
            ]
        }
    }

    fn glass() -> bool {
        AnyClass::get(c"NSGlassEffectView").is_some()
    }

    fn rect(w: f64, h: f64) -> NSRect {
        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(w, h))
    }

    struct Control {
        kind: Kind,
        view: Retained<NSView>,
        target: Retained<Target>,
        context: ComponentContext,
        props: Props,
        built: Vec<String>,
        tabs: Option<(Retained<AnyObject>, Retained<AnyObject>)>,
    }

    impl Control {
        /// # Safety
        /// The view is the control `kind` made.
        unsafe fn rebuild_items(&mut self) {
            let wanted: Vec<String> = self
                .props
                .items
                .iter()
                .chain(&self.props.bodies)
                .cloned()
                .collect();
            if self.built == wanted {
                return;
            }
            self.built = wanted;
            let view: &AnyObject = &self.view;
            // SAFETY: the caller's promise; each call is that control's
            // documented AppKit API.
            unsafe {
                match self.kind {
                    Kind::Radio => {
                        let old: Retained<AnyObject> = msg_send![view, arrangedSubviews];
                        let count: usize = msg_send![&*old, count];
                        for at in 0..count {
                            let radio: Retained<AnyObject> = msg_send![&*old, objectAtIndex: at];
                            let _: () = msg_send![&*radio, removeFromSuperview];
                        }
                        for (at, item) in self.props.items.iter().enumerate() {
                            let radio: Retained<AnyObject> = msg_send![
                                class(c"NSButton"),
                                radioButtonWithTitle: &*ns_string(item),
                                target: &*self.target,
                                action: sel!(act:)
                            ];
                            let _: () = msg_send![&*radio, setTag: at as isize];
                            let _: () = msg_send![view, addArrangedSubview: &*radio];
                        }
                    }
                    Kind::GlassBar => {
                        let stack: Retained<AnyObject> = if glass() {
                            msg_send![view, contentView]
                        } else {
                            let subviews: Retained<AnyObject> = msg_send![view, subviews];
                            msg_send![&*subviews, firstObject]
                        };
                        let old: Retained<AnyObject> = msg_send![&*stack, arrangedSubviews];
                        let count: usize = msg_send![&*old, count];
                        for at in 0..count {
                            let b: Retained<AnyObject> = msg_send![&*old, objectAtIndex: at];
                            let _: () = msg_send![&*b, removeFromSuperview];
                        }
                        for (at, symbol) in self.props.items.iter().enumerate() {
                            let name = self.props.bodies.get(at).cloned().unwrap_or_default();
                            let image: Option<Retained<AnyObject>> = msg_send![
                                class(c"NSImage"),
                                imageWithSystemSymbolName: &*ns_string(symbol),
                                accessibilityDescription: &*ns_string(&name)
                            ];
                            let Some(image) = image else { continue };
                            let b: Retained<AnyObject> = msg_send![
                                class(c"NSButton"),
                                buttonWithImage: &*image,
                                target: &*self.target,
                                action: sel!(act:)
                            ];
                            let _: () = msg_send![&*b, setBordered: false];
                            let _: () = msg_send![&*b, setTag: at as isize];
                            let _: () = msg_send![&*b, setToolTip: &*ns_string(&name)];
                            let _: () = msg_send![&*stack, addArrangedSubview: &*b];
                        }
                    }
                    Kind::Popup => {
                        let _: () = msg_send![view, removeAllItems];
                        for item in &self.props.items {
                            let _: () = msg_send![view, addItemWithTitle: &*ns_string(item)];
                        }
                        let _: () = msg_send![view, setAutoenablesItems: false];
                        for at in &self.props.disabled {
                            let item: Option<Retained<AnyObject>> =
                                msg_send![view, itemAtIndex: *at as isize];
                            if let Some(item) = item {
                                let _: () = msg_send![&*item, setEnabled: false];
                            }
                        }
                    }
                    Kind::Tabs => {
                        if let Some((segmented, _)) = &self.tabs {
                            let n = self.props.items.len() as isize;
                            let _: () = msg_send![&**segmented, setSegmentCount: n];
                            for (at, item) in self.props.items.iter().enumerate() {
                                let _: () = msg_send![
                                    &**segmented,
                                    setLabel: &*ns_string(item),
                                    forSegment: at as isize
                                ];
                            }
                            let _: () = msg_send![&**segmented, sizeToFit];
                        }
                    }
                    _ => {}
                }
            }
        }

        fn apply(&mut self) {
            // SAFETY: the view is the control `kind` made.
            unsafe { self.rebuild_items() };
            let view: &AnyObject = &self.view;
            let props = &self.props;
            let tint = props.tint.map(color);
            // SAFETY: each call is the documented AppKit API (macOS 11 and
            // later) of the control `kind` made.
            unsafe {
                match self.kind {
                    Kind::Slider => {
                        let _: () = msg_send![view, setMinValue: props.min];
                        let _: () = msg_send![view, setMaxValue: props.max];
                        let _: () = msg_send![view, setDoubleValue: props.value];
                        if let Some(tint) = &tint {
                            let _: () = msg_send![view, setTrackFillColor: &**tint];
                        }
                    }
                    Kind::Stepper => {
                        let _: () = msg_send![view, setMinValue: props.min];
                        let _: () = msg_send![view, setMaxValue: props.max];
                        let _: () = msg_send![view, setIncrement: props.step];
                        let _: () = msg_send![view, setDoubleValue: props.value];
                    }
                    Kind::Checkbox => {
                        let _: () = msg_send![view, setTitle: &*ns_string(&props.title)];
                        let _: () = msg_send![view, setState: isize::from(props.on)];
                    }
                    Kind::Radio => {
                        let radios: Retained<AnyObject> = msg_send![view, arrangedSubviews];
                        let count: usize = msg_send![&*radios, count];
                        for at in 0..count {
                            let radio: Retained<AnyObject> = msg_send![&*radios, objectAtIndex: at];
                            let on = at as isize == props.selected;
                            let _: () = msg_send![&*radio, setState: isize::from(on)];
                        }
                    }
                    Kind::Popup => {
                        let _: () = msg_send![view, selectItemAtIndex: props.selected.max(0)];
                    }
                    Kind::Progress => {
                        let _: () = msg_send![view, setDoubleValue: props.value];
                    }
                    Kind::Spinner => {}
                    Kind::GlassButton => {
                        let _: () = msg_send![view, setTitle: &*ns_string(&props.title)];
                        if glass() {
                            let _: () = msg_send![view, setBezelStyle: 16_usize];
                        }
                        let none: Option<&AnyObject> = None;
                        let bezel = if props.style == "prominent" {
                            tint.as_deref()
                        } else {
                            none
                        };
                        let _: () = msg_send![view, setBezelColor: bezel];
                        if !props.symbol.is_empty() {
                            let image: Option<Retained<AnyObject>> = msg_send![
                                class(c"NSImage"),
                                imageWithSystemSymbolName: &*ns_string(&props.symbol),
                                accessibilityDescription: none
                            ];
                            let _: () = msg_send![view, setImage: image.as_deref()];
                            let position: usize = if props.title.is_empty() { 1 } else { 7 };
                            let _: () = msg_send![view, setImagePosition: position];
                        }
                        if props.title.is_empty() {
                            let _: () = msg_send![view, setBordered: glass()];
                            let _: () = msg_send![view, setControlSize: 3_usize];
                            if glass() {
                                let _: () = msg_send![view, setBorderShape: 3_isize];
                            }
                            if !props.text.is_empty() {
                                let name = ns_string(&props.text);
                                let _: () = msg_send![view, setToolTip: &*name];
                                let _: () = msg_send![view, setAccessibilityLabel: &*name];
                            }
                        }
                    }
                    Kind::Menu => {}
                    Kind::Material => {
                        let material: isize = match props.style.as_str() {
                            "header" => 10,
                            "sidebar" => 7,
                            "window" => 12,
                            "clear" => 21,
                            _ => 3,
                        };
                        let _: () = msg_send![view, setMaterial: material];
                        let _: () = msg_send![view, setBlendingMode: 0_isize];
                        let state: isize = isize::from(props.style == "sidebar");
                        let _: () = msg_send![view, setState: state];
                    }
                    Kind::GlassBar => {
                        if glass() {
                            let style: isize = isize::from(props.style == "clear");
                            let _: () = msg_send![view, setStyle: style];
                        }
                    }
                    Kind::Date => {
                        let style: usize = if props.style == "calendar" { 1 } else { 0 };
                        let _: () = msg_send![view, setDatePickerStyle: style];
                        if props.has_date {
                            let date: Retained<AnyObject> = msg_send![
                                class(c"NSDate"),
                                dateWithTimeIntervalSince1970: props.value
                            ];
                            let _: () = msg_send![view, setDateValue: &*date];
                        }
                    }
                    Kind::Color => {
                        if let Some(c) = props.color {
                            let _: () = msg_send![view, setColor: &*color(c)];
                        }
                    }
                    Kind::Text | Kind::Search => {
                        let _: () = msg_send![
                            view,
                            setPlaceholderString: &*ns_string(&props.placeholder)
                        ];
                        if string_value(view) != props.text {
                            let _: () = msg_send![view, setStringValue: &*ns_string(&props.text)];
                        }
                    }
                    Kind::Tabs => {
                        if let Some((segmented, line)) = &self.tabs {
                            let _: () = msg_send![&**segmented, setSelectedSegment: props.selected];
                            if let Some(tint) = &tint {
                                let _: () =
                                    msg_send![&**segmented, setSelectedSegmentBezelColor: &**tint];
                            }
                            let body = usize::try_from(props.selected)
                                .ok()
                                .and_then(|at| props.bodies.get(at))
                                .cloned()
                                .unwrap_or_default();
                            let _: () = msg_send![&**line, setStringValue: &*ns_string(&body)];
                            let bounds: NSRect = msg_send![view, bounds];
                            let frame: NSRect = msg_send![&**segmented, frame];
                            let x = ((bounds.size.width - frame.size.width) / 2.0).max(0.0);
                            let y = bounds.size.height - frame.size.height;
                            let _: () = msg_send![
                                &**segmented,
                                setFrameOrigin: NSPoint::new(x, y)
                            ];
                        }
                    }
                }
                let size: NSSize = msg_send![view, fittingSize];
                let (w, h) = match self.kind {
                    Kind::Progress => (0.0, size.height.max(20.0)),
                    Kind::Spinner => (32.0, 32.0),
                    Kind::GlassBar => (self.props.items.len() as f64 * 36.0 + 16.0, 44.0),
                    Kind::GlassButton if self.props.title.is_empty() => {
                        (super::ICON_BUTTON, super::ICON_BUTTON)
                    }
                    Kind::Color => (size.width.max(44.0), size.height.max(24.0)),
                    _ => (size.width.max(0.0), size.height.max(0.0)),
                };
                self.context.set_size(w as f32, h as f32);
            }
        }
    }

    impl NativeComponent for Control {
        fn view(&self) -> Retained<NSView> {
            self.view.clone()
        }

        fn set_prop(&mut self, name: &str, value: Option<&JsonValue>) {
            if self.props.take(name, value) {
                self.apply();
            }
        }
    }

    fn make(kind: Kind, context: ComponentContext) -> Box<dyn NativeComponent> {
        let mtm = MainThreadMarker::new().expect("components are made on the main thread");
        let target = Target::new(mtm, kind, context.clone());
        // SAFETY: each control's documented initializer, then NSControl's
        // target and action (or the delegate the kind reports through).
        let view: Retained<NSView> = unsafe {
            let name: &CStr = match kind {
                Kind::Slider => c"NSSlider",
                Kind::Checkbox => c"NSButton",
                Kind::Radio => c"NSStackView",
                Kind::Popup => c"NSPopUpButton",
                Kind::Stepper => c"NSStepper",
                Kind::Progress | Kind::Spinner => c"NSProgressIndicator",
                Kind::Date => c"NSDatePicker",
                Kind::Color => c"NSColorWell",
                Kind::Text => c"NSTextField",
                Kind::Search => c"NSSearchField",
                Kind::Tabs | Kind::Menu => c"NSView",
                Kind::GlassButton => c"NSButton",
                Kind::GlassBar if glass() => c"NSGlassEffectView",
                Kind::GlassBar | Kind::Material => c"NSVisualEffectView",
            };
            let view: Retained<NSView> =
                msg_send![msg_send![class(name), alloc], initWithFrame: rect(160.0, 24.0)];
            let v: &AnyObject = &view;
            match kind {
                Kind::Radio => {
                    let _: () = msg_send![v, setOrientation: 1_isize];
                    let _: () = msg_send![v, setAlignment: 5_isize];
                    let _: () = msg_send![v, setSpacing: 6.0_f64];
                }
                Kind::Tabs | Kind::Material | Kind::Menu => {}
                Kind::GlassBar => {
                    let stack: Retained<NSView> = msg_send![
                        msg_send![class(c"NSStackView"), alloc],
                        initWithFrame: rect(160.0, 44.0)
                    ];
                    let _: () = msg_send![&*stack, setOrientation: 0_isize];
                    let _: () = msg_send![&*stack, setDistribution: 1_isize];
                    let _: () = msg_send![&*stack, setSpacing: 0.0_f64];
                    if glass() {
                        let _: () = msg_send![v, setCornerRadius: 22.0_f64];
                        let _: () = msg_send![v, setContentView: &*stack];
                    } else {
                        let _: () = msg_send![v, setWantsLayer: true];
                        let layer: Retained<AnyObject> = msg_send![v, layer];
                        let _: () = msg_send![&*layer, setCornerRadius: 22.0_f64];
                        let _: () = msg_send![&*stack, setAutoresizingMask: 2_usize | 16_usize];
                        let _: () = msg_send![v, addSubview: &*stack];
                    }
                }
                Kind::Text | Kind::Search => {
                    let _: () = msg_send![v, setDelegate: &*target];
                    if kind == Kind::Text {
                        let _: () = msg_send![v, setBezeled: true];
                        let _: () = msg_send![v, setBezelStyle: 1_usize];
                    }
                }
                Kind::Progress | Kind::Spinner => {
                    let spinning = kind == Kind::Spinner;
                    let _: () = msg_send![v, setStyle: usize::from(spinning)];
                    let _: () = msg_send![v, setIndeterminate: spinning];
                    let _: () = msg_send![v, setMinValue: 0.0_f64];
                    let _: () = msg_send![v, setMaxValue: 1.0_f64];
                    if spinning {
                        let none: Option<&AnyObject> = None;
                        let _: () = msg_send![v, startAnimation: none];
                    }
                }
                _ => {
                    let _: () = msg_send![v, setTarget: &*target];
                    let _: () = msg_send![v, setAction: sel!(act:)];
                }
            }
            match kind {
                Kind::Checkbox => {
                    let _: () = msg_send![v, setButtonType: 3_usize];
                }
                Kind::Slider => {
                    let _: () = msg_send![v, setContinuous: true];
                }
                Kind::Stepper => {
                    let _: () = msg_send![v, setValueWraps: false];
                }
                Kind::Date => {
                    let _: () = msg_send![v, setDatePickerElements: 0x00e0_usize];
                    let _: () = msg_send![v, setBezeled: true];
                }
                Kind::Color if v.class().responds_to(sel!(setColorWellStyle:)) => {
                    let _: () = msg_send![v, setColorWellStyle: 2_isize];
                }
                _ => {}
            }
            view
        };
        // SAFETY: as above: NSBox, NSSegmentedControl and NSTextField's
        // documented API.
        let tabs = (kind == Kind::Tabs).then(|| unsafe { tab_parts(&view, &target) });
        let mut control = Control {
            kind,
            view,
            target,
            context,
            props: Props::new(),
            built: Vec::new(),
            tabs,
        };
        control.apply();
        Box::new(control)
    }

    /// # Safety
    /// `container` is a plain NSView.
    unsafe fn tab_parts(
        container: &NSView,
        target: &Target,
    ) -> (Retained<AnyObject>, Retained<AnyObject>) {
        let (w, h) = (400.0, 150.0);
        // SAFETY: the caller's promise; NSView, NSBox, NSSegmentedControl
        // and NSTextField's documented API.
        unsafe {
            let _: () = msg_send![container, setFrame: rect(w, h)];
            let boxed: Retained<NSView> =
                msg_send![msg_send![class(c"NSBox"), alloc], initWithFrame: rect(w, h - 11.0)];
            let _: () = msg_send![&*boxed, setTitlePosition: 0_usize];
            let _: () = msg_send![&*boxed, setAutoresizingMask: 2_usize | 16_usize];
            let _: () = msg_send![container, addSubview: &*boxed];
            let line: Retained<AnyObject> = msg_send![
                class(c"NSTextField"),
                wrappingLabelWithString: &*ns_string("")
            ];
            let content: Retained<NSView> = msg_send![&*boxed, contentView];
            let inner: NSRect = msg_send![&*content, bounds];
            let _: () = msg_send![
                &*line,
                setFrame: NSRect::new(
                    NSPoint::new(12.0, inner.size.height - 52.0),
                    NSSize::new(inner.size.width - 24.0, 36.0)
                )
            ];
            let _: () = msg_send![&*line, setAutoresizingMask: 2_usize | 8_usize];
            let _: () = msg_send![&*content, addSubview: &*line];
            let segmented: Retained<AnyObject> = msg_send![
                msg_send![class(c"NSSegmentedControl"), alloc],
                initWithFrame: rect(240.0, 24.0)
            ];
            let _: () = msg_send![&*segmented, setTrackingMode: 0_usize];
            let _: () = msg_send![&*segmented, setTarget: target];
            let _: () = msg_send![&*segmented, setAction: sel!(act:)];
            let _: () = msg_send![&*segmented, setAutoresizingMask: 1_usize | 4_usize | 8_usize];
            let _: () = msg_send![container, addSubview: &*segmented];
            (segmented, line)
        }
    }

    pub fn register(components: &Components) {
        for (name, kind) in KINDS {
            if kind == Kind::Menu {
                continue;
            }
            components.register(
                name,
                Rc::new(move |context: ComponentContext| make(kind, context)),
            );
        }
    }
}

#[cfg(target_os = "ios")]
mod ios {
    use std::{
        ffi::{CStr, CString, c_char},
        rc::Rc,
    };

    use nsh_core::JsonValue;
    use nsh_platform_ios::{ComponentContext, Components, NativeComponent};
    use objc2::{
        DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
        rc::Retained,
        runtime::{AnyClass, AnyObject, NSObject},
        sel,
    };
    use objc2_core_foundation::CGSize;
    use objc2_ui_kit::UIView;

    use super::{KINDS, Kind, Props};

    const VALUE_CHANGED: usize = 1 << 12;
    const EDITING_CHANGED: usize = 1 << 17;
    const EDITING_END_ON_EXIT: usize = 1 << 19;
    const PRIMARY_ACTION: usize = 1 << 13;

    struct Ivars {
        kind: Kind,
        context: ComponentContext,
    }

    define_class!(
        // SAFETY: NSObject has no subclassing requirements; the target only
        // reads its control and forwards to the component's context.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "NshStarterKitTarget"]
        #[ivars = Ivars]
        struct Target;

        impl Target {
            #[unsafe(method(act:))]
            fn act(&self, sender: &AnyObject) {
                let ivars = self.ivars();
                // SAFETY: each read is the documented getter of the control
                // `kind` made, `sender` being that control.
                let data = unsafe {
                    match ivars.kind {
                        Kind::Slider => {
                            let v: f32 = msg_send![sender, value];
                            serde_json::json!({ "value": v })
                        }
                        Kind::Stepper => {
                            let v: f64 = msg_send![sender, value];
                            serde_json::json!({ "value": v })
                        }
                        Kind::Date => {
                            let date: Retained<AnyObject> = msg_send![sender, date];
                            let v: f64 = msg_send![&*date, timeIntervalSince1970];
                            serde_json::json!({ "value": v })
                        }
                        Kind::Color => {
                            let c: Option<Retained<AnyObject>> = msg_send![sender, selectedColor];
                            let Some(c) = c else { return };
                            let (mut r, mut g, mut b, mut a) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
                            let _: bool = msg_send![
                                &*c,
                                getRed: &mut r,
                                green: &mut g,
                                blue: &mut b,
                                alpha: &mut a
                            ];
                            serde_json::json!({ "rgb": [r, g, b] })
                        }
                        Kind::GlassButton | Kind::GlassBar => {
                            let tag: isize = msg_send![sender, tag];
                            serde_json::json!({ "index": tag })
                        }
                        Kind::Text | Kind::Search => {
                            let s: Option<Retained<AnyObject>> = msg_send![sender, text];
                            serde_json::json!({ "text": rust_string(s.as_deref()) })
                        }
                        _ => return,
                    }
                };
                ivars.context.emit("change", data);
            }
        }
    );

    impl Target {
        fn new(mtm: MainThreadMarker, kind: Kind, context: ComponentContext) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(Ivars { kind, context });
            // SAFETY: NSObject's designated initializer.
            unsafe { msg_send![super(this), init] }
        }
    }

    fn class(name: &CStr) -> &'static AnyClass {
        AnyClass::get(name).expect("a UIKit class")
    }

    fn ns_string(text: &str) -> Retained<AnyObject> {
        let text = CString::new(text.replace('\0', "")).unwrap_or_default();
        // SAFETY: NSString's documented factory, with a NUL-terminated
        // UTF-8 buffer that outlives the call.
        unsafe { msg_send![class(c"NSString"), stringWithUTF8String: text.as_ptr()] }
    }

    fn rust_string(s: Option<&AnyObject>) -> String {
        let Some(s) = s else {
            return String::new();
        };
        // SAFETY: NSString's `UTF8String`, valid while `s` lives.
        unsafe {
            let p: *const c_char = msg_send![s, UTF8String];
            if p.is_null() {
                String::new()
            } else {
                CStr::from_ptr(p).to_string_lossy().into_owned()
            }
        }
    }

    fn color([r, g, b]: [f64; 3]) -> Retained<AnyObject> {
        // SAFETY: UIColor's documented factory.
        unsafe { msg_send![class(c"UIColor"), colorWithRed: r, green: g, blue: b, alpha: 1.0_f64] }
    }

    /// # Safety
    /// UIKit's main thread.
    unsafe fn submenu(
        context: &ComponentContext,
        at: usize,
        title: &str,
        labels: &[String],
        checked: &[usize],
    ) -> Retained<AnyObject> {
        // SAFETY: the caller's promise; UIAction, UIMenu and NSArray's
        // documented factories (iOS 14 and later).
        unsafe {
            let mut children: Vec<Retained<AnyObject>> = Vec::new();
            for (child, label) in labels.iter().enumerate() {
                let context = context.clone();
                let handler = block2::RcBlock::new(move |_: *mut AnyObject| {
                    context.emit("change", serde_json::json!({ "index": at, "child": child }));
                });
                let none: Option<&AnyObject> = None;
                let action: Retained<AnyObject> = msg_send![
                    class(c"UIAction"),
                    actionWithTitle: &*ns_string(label),
                    image: none,
                    identifier: none,
                    handler: &*handler
                ];
                if checked.contains(&child) {
                    let _: () = msg_send![&*action, setState: 1_isize];
                }
                children.push(action);
            }
            let ptrs: Vec<*const AnyObject> = children.iter().map(Retained::as_ptr).collect();
            let list: Retained<AnyObject> = msg_send![
                class(c"NSArray"),
                arrayWithObjects: ptrs.as_ptr(),
                count: ptrs.len()
            ];
            msg_send![class(c"UIMenu"), menuWithTitle: &*ns_string(title), children: &*list]
        }
    }

    struct Control {
        kind: Kind,
        view: Retained<UIView>,
        target: Retained<Target>,
        context: ComponentContext,
        props: Props,
        built: Vec<String>,
        built_selected: isize,
        built_disabled: Vec<usize>,
        built_marks: Marks,
    }

    type Marks = (
        Vec<usize>,
        Vec<usize>,
        String,
        Vec<(Vec<String>, Vec<usize>)>,
    );

    impl Control {
        /// # Safety
        /// The view is a UIButton.
        unsafe fn rebuild_action_menu(&mut self) {
            let marks = (
                self.props.destructive.clone(),
                self.props.checked.clone(),
                self.props.text.clone(),
                self.props.children.clone(),
            );
            if self.built == self.props.items && self.built_marks == marks {
                return;
            }
            self.built = self.props.items.clone();
            self.built_marks = marks;
            // SAFETY: the caller's promise; UIAction, UIMenu and NSArray's
            // documented factories (iOS 14 and later).
            unsafe {
                let mut actions: Vec<Retained<AnyObject>> = Vec::new();
                for (at, item) in self.props.items.iter().enumerate() {
                    if let Some((labels, checked)) = self
                        .props
                        .children
                        .get(at)
                        .filter(|(labels, _)| !labels.is_empty())
                    {
                        actions.push(submenu(&self.context, at, item, labels, checked));
                        continue;
                    }
                    let context = self.context.clone();
                    let handler = block2::RcBlock::new(move |_: *mut AnyObject| {
                        context.emit("change", serde_json::json!({ "index": at }));
                    });
                    let none: Option<&AnyObject> = None;
                    let action: Retained<AnyObject> = msg_send![
                        class(c"UIAction"),
                        actionWithTitle: &*ns_string(item),
                        image: none,
                        identifier: none,
                        handler: &*handler
                    ];
                    if self.props.checked.contains(&at) {
                        let _: () = msg_send![&*action, setState: 1_isize];
                    }
                    if self.props.destructive.contains(&at) {
                        let _: () = msg_send![&*action, setAttributes: 2_usize];
                    }
                    actions.push(action);
                }
                let ptrs: Vec<*const AnyObject> = actions.iter().map(Retained::as_ptr).collect();
                let list: Retained<AnyObject> = msg_send![
                    class(c"NSArray"),
                    arrayWithObjects: ptrs.as_ptr(),
                    count: ptrs.len()
                ];
                let menu: Retained<AnyObject> = msg_send![
                    class(c"UIMenu"),
                    menuWithTitle: &*ns_string(&self.props.text),
                    children: &*list
                ];
                let view: &AnyObject = &self.view;
                let _: () = msg_send![view, setMenu: &*menu];
            }
        }

        /// # Safety
        /// The view is a UIButton.
        unsafe fn rebuild_menu(&mut self) {
            if self.built == self.props.items
                && self.built_selected == self.props.selected
                && self.built_disabled == self.props.disabled
            {
                return;
            }
            // why: UIKit throws if a selecting menu has no enabled item to select.
            let enabled = |at: usize| !self.props.disabled.contains(&at);
            let count = self.props.items.len();
            let wanted = usize::try_from(self.props.selected.max(0)).unwrap_or(0);
            let Some(chosen) = (wanted < count && enabled(wanted))
                .then_some(wanted)
                .or_else(|| (0..count).find(|at| enabled(*at)))
            else {
                return;
            };
            self.built = self.props.items.clone();
            self.built_selected = self.props.selected;
            self.built_disabled = self.props.disabled.clone();
            // SAFETY: the caller's promise; UIAction, UIMenu and NSArray's
            // documented factories (iOS 14 and later).
            unsafe {
                let mut actions: Vec<Retained<AnyObject>> = Vec::new();
                for (at, item) in self.props.items.iter().enumerate() {
                    let context = self.context.clone();
                    let handler = block2::RcBlock::new(move |_: *mut AnyObject| {
                        context.emit("change", serde_json::json!({ "index": at }));
                    });
                    let none: Option<&AnyObject> = None;
                    let action: Retained<AnyObject> = msg_send![
                        class(c"UIAction"),
                        actionWithTitle: &*ns_string(item),
                        image: none,
                        identifier: none,
                        handler: &*handler
                    ];
                    if at == chosen {
                        let _: () = msg_send![&*action, setState: 1_isize];
                    }
                    if self.props.disabled.contains(&at) {
                        let _: () = msg_send![&*action, setAttributes: 1_usize];
                    }
                    actions.push(action);
                }
                let ptrs: Vec<*const AnyObject> = actions.iter().map(Retained::as_ptr).collect();
                let list: Retained<AnyObject> = msg_send![
                    class(c"NSArray"),
                    arrayWithObjects: ptrs.as_ptr(),
                    count: ptrs.len()
                ];
                let menu: Retained<AnyObject> =
                    msg_send![class(c"UIMenu"), menuWithChildren: &*list];
                let view: &AnyObject = &self.view;
                let _: () = msg_send![view, setMenu: &*menu];
            }
        }

        /// # Safety
        /// The view is the bar's UIVisualEffectView, holding its stack.
        unsafe fn rebuild_bar(&mut self) {
            if self.built == self.props.items {
                return;
            }
            self.built = self.props.items.clone();
            // SAFETY: the caller's promise; UIStackView, UIButton and
            // UIImage's documented API.
            unsafe {
                let content: Retained<AnyObject> = msg_send![&*self.view, contentView];
                let subviews: Retained<AnyObject> = msg_send![&*content, subviews];
                let stack: Retained<AnyObject> = msg_send![&*subviews, firstObject];
                let old: Retained<AnyObject> = msg_send![&*stack, arrangedSubviews];
                let count: usize = msg_send![&*old, count];
                for at in 0..count {
                    let b: Retained<AnyObject> = msg_send![&*old, objectAtIndex: at];
                    let _: () = msg_send![&*b, removeFromSuperview];
                }
                for (at, symbol) in self.props.items.iter().enumerate() {
                    let b: Retained<AnyObject> =
                        msg_send![class(c"UIButton"), buttonWithType: 1_isize];
                    let image: Option<Retained<AnyObject>> =
                        msg_send![class(c"UIImage"), systemImageNamed: &*ns_string(symbol)];
                    let _: () = msg_send![&*b, setImage: image.as_deref(), forState: 0_usize];
                    if let Some(name) = self.props.bodies.get(at) {
                        let _: () = msg_send![&*b, setAccessibilityLabel: &*ns_string(name)];
                    }
                    let _: () = msg_send![&*b, setTag: at as isize];
                    let _: () = msg_send![
                        &*b,
                        addTarget: &*self.target,
                        action: sel!(act:),
                        forControlEvents: PRIMARY_ACTION
                    ];
                    let _: () = msg_send![&*stack, addArrangedSubview: &*b];
                }
            }
        }

        fn apply(&mut self) {
            if self.kind == Kind::Popup {
                // SAFETY: a pop-up is a UIButton.
                unsafe { self.rebuild_menu() };
            }
            if self.kind == Kind::GlassBar {
                // SAFETY: made as the bar in `make`.
                unsafe { self.rebuild_bar() };
            }
            if self.kind == Kind::Menu {
                // SAFETY: a menu button is a UIButton.
                unsafe { self.rebuild_action_menu() };
            }
            let view: &AnyObject = &self.view;
            let props = &self.props;
            let tint = props.tint.map(color);
            // SAFETY: each call is the documented UIKit API (iOS 15 and
            // later) of the control `kind` made.
            unsafe {
                match self.kind {
                    Kind::Slider => {
                        let _: () = msg_send![view, setMinimumValue: props.min as f32];
                        let _: () = msg_send![view, setMaximumValue: props.max as f32];
                        let _: () = msg_send![view, setValue: props.value as f32, animated: false];
                        if let Some(tint) = &tint {
                            let _: () = msg_send![view, setMinimumTrackTintColor: &**tint];
                        }
                    }
                    Kind::Stepper => {
                        let _: () = msg_send![view, setMinimumValue: props.min];
                        let _: () = msg_send![view, setMaximumValue: props.max];
                        let _: () = msg_send![view, setStepValue: props.step];
                        let _: () = msg_send![view, setValue: props.value];
                    }
                    Kind::Progress => {
                        let _: () =
                            msg_send![view, setProgress: props.value as f32, animated: false];
                        if let Some(tint) = &tint {
                            let _: () = msg_send![view, setProgressTintColor: &**tint];
                        }
                    }
                    Kind::Date => {
                        let style: isize = if props.style == "calendar" { 3 } else { 2 };
                        let _: () = msg_send![view, setPreferredDatePickerStyle: style];
                        if props.has_date {
                            let date: Retained<AnyObject> = msg_send![
                                class(c"NSDate"),
                                dateWithTimeIntervalSince1970: props.value
                            ];
                            let _: () = msg_send![view, setDate: &*date];
                        }
                        if let Some(tint) = &tint {
                            let _: () = msg_send![view, setTintColor: &**tint];
                        }
                    }
                    Kind::Color => {
                        if let Some(c) = props.color {
                            let _: () = msg_send![view, setSelectedColor: &*color(c)];
                        }
                    }
                    Kind::Text | Kind::Search => {
                        let _: () =
                            msg_send![view, setPlaceholder: &*ns_string(&props.placeholder)];
                        let now: Option<Retained<AnyObject>> = msg_send![view, text];
                        if rust_string(now.as_deref()) != props.text {
                            let _: () = msg_send![view, setText: &*ns_string(&props.text)];
                        }
                        if let Some(tint) = &tint {
                            let _: () = msg_send![view, setTintColor: &**tint];
                        }
                    }
                    Kind::Popup => {
                        if let Some(tint) = &tint {
                            let _: () = msg_send![view, setTintColor: &**tint];
                        }
                    }
                    Kind::Menu => {
                        let config: Retained<AnyObject> =
                            msg_send![class(c"UIButtonConfiguration"), plainButtonConfiguration];
                        if !props.title.is_empty() {
                            let _: () = msg_send![&*config, setTitle: &*ns_string(&props.title)];
                        }
                        if !props.symbol.is_empty() {
                            let image: Option<Retained<AnyObject>> = msg_send![
                                class(c"UIImage"),
                                systemImageNamed: &*ns_string(&props.symbol)
                            ];
                            let _: () = msg_send![&*config, setImage: image.as_deref()];
                            let _: () = msg_send![&*config, setImagePadding: 4.0_f64];
                            if !props.title.is_empty() {
                                let _: () = msg_send![&*config, setImagePlacement: 8_usize];
                            }
                        }
                        let _: () = msg_send![view, setConfiguration: &*config];
                        if let Some(tint) = &tint {
                            let _: () = msg_send![view, setTintColor: &**tint];
                        }
                        if !props.placeholder.is_empty() {
                            let _: () = msg_send![
                                view,
                                setAccessibilityLabel: &*ns_string(&props.placeholder)
                            ];
                        }
                    }
                    Kind::GlassButton => {
                        let configs = class(c"UIButtonConfiguration");
                        let prominent = props.style == "prominent";
                        let config: Retained<AnyObject> = if prominent
                            && configs.responds_to(sel!(prominentGlassButtonConfiguration))
                        {
                            msg_send![configs, prominentGlassButtonConfiguration]
                        } else if configs.responds_to(sel!(glassButtonConfiguration)) {
                            msg_send![configs, glassButtonConfiguration]
                        } else if prominent {
                            msg_send![configs, filledButtonConfiguration]
                        } else {
                            msg_send![configs, grayButtonConfiguration]
                        };
                        let _: () = msg_send![&*config, setTitle: &*ns_string(&props.title)];
                        if !props.symbol.is_empty() {
                            let image: Option<Retained<AnyObject>> = msg_send![
                                class(c"UIImage"),
                                systemImageNamed: &*ns_string(&props.symbol)
                            ];
                            let _: () = msg_send![&*config, setImage: image.as_deref()];
                            let _: () = msg_send![&*config, setImagePadding: 6.0_f64];
                        }
                        let _: () = msg_send![view, setConfiguration: &*config];
                        if let Some(tint) = &tint {
                            let _: () = msg_send![view, setTintColor: &**tint];
                        }
                    }
                    Kind::GlassBar => {
                        if let Some(glass) = AnyClass::get(c"UIGlassEffect") {
                            let style = isize::from(props.style == "clear");
                            let effect: Retained<AnyObject> =
                                msg_send![glass, effectWithStyle: style];
                            let _: () = msg_send![view, setEffect: &*effect];
                        }
                        let content: Retained<AnyObject> = msg_send![view, contentView];
                        let bounds: objc2_core_foundation::CGRect = msg_send![&*content, bounds];
                        let subviews: Retained<AnyObject> = msg_send![&*content, subviews];
                        let stack: Retained<AnyObject> = msg_send![&*subviews, firstObject];
                        let _: () = msg_send![&*stack, setFrame: bounds];
                    }
                    _ => {}
                }
                let size: CGSize = msg_send![view, intrinsicContentSize];
                let (w, h) = match self.kind {
                    Kind::Progress => (0.0, 4.0),
                    Kind::Text | Kind::Search => (0.0, size.height.max(36.0)),
                    Kind::Color => (36.0, 36.0),
                    Kind::GlassBar => (props.items.len() as f64 * 44.0 + 16.0, 48.0),
                    Kind::Menu => (size.width.max(44.0), size.height.max(44.0)),
                    _ => (size.width.max(0.0), size.height.max(0.0)),
                };
                self.context.set_size(w as f32, h as f32);
            }
        }
    }

    impl NativeComponent for Control {
        fn view(&self) -> &UIView {
            &self.view
        }

        fn set_prop(&mut self, name: &str, value: Option<&JsonValue>) {
            if self.props.take(name, value) {
                self.apply();
            }
        }
    }

    fn make(kind: Kind, context: ComponentContext) -> Box<dyn NativeComponent> {
        let mtm = MainThreadMarker::new().expect("components are made on the main thread");
        let target = Target::new(mtm, kind, context.clone());
        // SAFETY: each control's documented initializer, then UIControl's
        // target-action registration.
        let view: Retained<UIView> = unsafe {
            let view: Retained<UIView> = match kind {
                Kind::Popup => {
                    let b: Retained<UIView> =
                        msg_send![class(c"UIButton"), buttonWithType: 1_isize];
                    let _: () = msg_send![&*b, setShowsMenuAsPrimaryAction: true];
                    let _: () = msg_send![&*b, setChangesSelectionAsPrimaryAction: true];
                    b
                }
                Kind::Menu => {
                    let b: Retained<UIView> =
                        msg_send![class(c"UIButton"), buttonWithType: 1_isize];
                    let _: () = msg_send![&*b, setShowsMenuAsPrimaryAction: true];
                    b
                }
                Kind::Progress => {
                    msg_send![msg_send![class(c"UIProgressView"), alloc], initWithProgressViewStyle: 0_isize]
                }
                Kind::GlassButton => msg_send![class(c"UIButton"), buttonWithType: 1_isize],
                Kind::GlassBar => {
                    let effect: Retained<AnyObject> = match AnyClass::get(c"UIGlassEffect") {
                        Some(glass) => msg_send![glass, effectWithStyle: 0_isize],
                        None => msg_send![class(c"UIBlurEffect"), effectWithStyle: 8_isize],
                    };
                    let bar: Retained<UIView> = msg_send![
                        msg_send![class(c"UIVisualEffectView"), alloc],
                        initWithEffect: &*effect
                    ];
                    let layer: Retained<AnyObject> = msg_send![&*bar, layer];
                    let _: () = msg_send![&*layer, setCornerRadius: 24.0_f64];
                    let _: () = msg_send![&*bar, setClipsToBounds: true];
                    let stack: Retained<AnyObject> =
                        msg_send![msg_send![class(c"UIStackView"), alloc], init];
                    let _: () = msg_send![&*stack, setDistribution: 1_isize];
                    let _: () = msg_send![&*stack, setAutoresizingMask: 2_usize | 16_usize];
                    let content: Retained<AnyObject> = msg_send![&*bar, contentView];
                    let _: () = msg_send![&*content, addSubview: &*stack];
                    bar
                }
                Kind::Spinner => {
                    let s: Retained<UIView> = msg_send![
                        msg_send![class(c"UIActivityIndicatorView"), alloc],
                        initWithActivityIndicatorStyle: 100_isize
                    ];
                    let _: () = msg_send![&*s, startAnimating];
                    s
                }
                _ => {
                    let name: &CStr = match kind {
                        Kind::Slider => c"UISlider",
                        Kind::Stepper => c"UIStepper",
                        Kind::Date => c"UIDatePicker",
                        Kind::Color => c"UIColorWell",
                        Kind::Text => c"UITextField",
                        Kind::Search => c"UISearchTextField",
                        _ => c"UIView",
                    };
                    msg_send![msg_send![class(name), alloc], init]
                }
            };
            let v: &AnyObject = &view;
            if kind == Kind::Date {
                let _: () = msg_send![v, setDatePickerMode: 1_isize];
            }
            if kind == Kind::Text {
                let _: () = msg_send![v, setBorderStyle: 3_isize];
            }
            if kind == Kind::Search {
                let _: () = msg_send![v, setReturnKeyType: 6_isize];
            }
            let events = match kind {
                Kind::GlassButton => PRIMARY_ACTION,
                Kind::Text | Kind::Search => EDITING_CHANGED | EDITING_END_ON_EXIT,
                Kind::Slider | Kind::Stepper | Kind::Date | Kind::Color => VALUE_CHANGED,
                _ => 0,
            };
            if events != 0 {
                let _: () = msg_send![
                    v,
                    addTarget: &*target,
                    action: sel!(act:),
                    forControlEvents: events
                ];
            }
            view
        };
        let mut control = Control {
            kind,
            view,
            target,
            context,
            props: Props::new(),
            built: Vec::new(),
            built_selected: -2,
            built_disabled: Vec::new(),
            built_marks: (Vec::new(), Vec::new(), String::new(), Vec::new()),
        };
        control.apply();
        Box::new(control)
    }

    pub fn register(components: &Components) {
        for (name, kind) in KINDS {
            if matches!(
                kind,
                Kind::Checkbox | Kind::Radio | Kind::Tabs | Kind::Material
            ) {
                continue;
            }
            components.register(
                name,
                Rc::new(move |context: ComponentContext| make(kind, context)),
            );
        }
    }
}
