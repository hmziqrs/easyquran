use nsh_core::{JsonValue, element::NativeEvent, prelude::*};

use super::{accent, on_apple};

pub const BUTTON: &str = "eq.native-button";
pub const SWITCH: &str = "eq.native-switch";
pub const SEGMENTED: &str = "eq.native-segmented";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum NativeButtonStyle {
    #[default]
    Filled,
    Tinted,
    Gray,
    Plain,
    Glass,
}

impl NativeButtonStyle {
    pub fn key(self) -> &'static str {
        match self {
            NativeButtonStyle::Filled => "filled",
            NativeButtonStyle::Tinted => "tinted",
            NativeButtonStyle::Gray => "gray",
            NativeButtonStyle::Plain => "plain",
            NativeButtonStyle::Glass => "glass",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Event)]
pub enum NativeButtonEvent {
    Press,
}

#[derive(Debug, Clone, PartialEq, Props)]
pub struct NativeButtonProps {
    pub title: Prop<SharedString>,
    #[prop(default)]
    pub style: Prop<NativeButtonStyle>,
    pub symbol: Prop<Option<SharedString>>,
}

#[component]
pub fn NativeButton(props: NativeButtonProps, cx: Scope<NativeButtonEvent>) -> impl IntoElement {
    if !on_apple() {
        return view()
            .child(text(props.title))
            .on_press(move || cx.emit(NativeButtonEvent::Press))
            .self_start()
            .into_element();
    }
    native(BUTTON)
        .prop("title", move || {
            JsonValue::from(props.title.get().to_string())
        })
        .prop("style", move || JsonValue::from(props.style.get().key()))
        .prop("symbol", move || {
            props
                .symbol
                .get()
                .map_or(JsonValue::Null, |s| JsonValue::from(s.to_string()))
        })
        .prop("tint", accent)
        .on_native_event(move |e: &NativeEvent| {
            if &*e.name == "press" {
                cx.emit(NativeButtonEvent::Press);
            }
        })
        .self_start()
        .into_element()
}

#[derive(Debug, Clone, PartialEq, Event)]
pub enum NativeSwitchEvent {
    Change(bool),
}

#[derive(Debug, Clone, PartialEq, Props)]
pub struct NativeSwitchProps {
    pub on: Prop<bool>,
}

#[component]
pub fn NativeSwitch(props: NativeSwitchProps, cx: Scope<NativeSwitchEvent>) -> impl IntoElement {
    if !on_apple() {
        return view()
            .on_press(move || cx.emit(NativeSwitchEvent::Change(!props.on.get())))
            .into_element();
    }
    native(SWITCH)
        .prop("on", move || JsonValue::from(props.on.get()))
        .prop("tint", accent)
        .on_native_event(move |e: &NativeEvent| {
            if &*e.name == "change" {
                cx.emit(NativeSwitchEvent::Change(
                    e.data["on"].as_bool().unwrap_or_default(),
                ));
            }
        })
        .into_element()
}

#[derive(Debug, Clone, PartialEq, Event)]
pub enum NativeSegmentedEvent {
    Change(f64),
}

#[derive(Debug, Clone, PartialEq, Props)]
pub struct NativeSegmentedProps {
    pub items: Prop<Vec<String>>,
    #[prop(default)]
    pub selected: Prop<f64>,
}

#[component]
pub fn NativeSegmented(
    props: NativeSegmentedProps,
    cx: Scope<NativeSegmentedEvent>,
) -> impl IntoElement {
    if !on_apple() {
        return view().flex_row().self_start().into_element();
    }
    native(SEGMENTED)
        .prop("items", move || JsonValue::from(props.items.get()))
        .prop("selected", move || {
            JsonValue::from(props.selected.get() as i64)
        })
        .prop("tint", accent)
        .on_native_event(move |e: &NativeEvent| {
            if &*e.name == "change"
                && let Some(at) = e.data["index"].as_f64()
            {
                cx.emit(NativeSegmentedEvent::Change(at));
            }
        })
        .self_start()
        .into_element()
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
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Button,
    Switch,
    Segmented,
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
struct Props {
    title: String,
    style: String,
    symbol: Option<String>,
    tint: Option<[f64; 3]>,
    items: Vec<String>,
    selected: isize,
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
impl Default for Props {
    fn default() -> Self {
        Props {
            title: String::new(),
            style: String::new(),
            symbol: None,
            tint: None,
            items: Vec::new(),
            selected: -1,
        }
    }
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
impl Props {
    fn take(&mut self, name: &str, value: Option<&JsonValue>) -> bool {
        let text = || value.and_then(JsonValue::as_str).map(str::to_owned);
        match name {
            "title" => self.title = text().unwrap_or_default(),
            "style" => self.style = text().unwrap_or_default(),
            "symbol" => self.symbol = text(),
            "tint" => self.tint = rgb(value),
            "selected" => self.selected = value.and_then(JsonValue::as_i64).unwrap_or(-1) as isize,
            "items" => {
                self.items = value
                    .and_then(JsonValue::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(|i| i.as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default();
            }
            _ => return false,
        }
        true
    }
}

#[cfg(target_os = "ios")]
pub use ios::register as register_ios;

#[cfg(target_os = "macos")]
pub use macos::register as register_macos;

#[cfg(target_os = "ios")]
mod ios {
    use std::{ffi::CString, rc::Rc};

    use nsh_core::JsonValue;
    use nsh_platform_ios::{ComponentContext, Components, NativeComponent};
    use objc2::{
        DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
        rc::Retained,
        runtime::{AnyClass, AnyObject, NSObject, Sel},
        sel,
    };
    use objc2_core_foundation::CGSize;
    use objc2_ui_kit::UIView;

    use super::{BUTTON, Kind, Props, SEGMENTED, SWITCH};

    const VALUE_CHANGED: usize = 1 << 12;
    const PRIMARY_ACTION: usize = 1 << 13;

    define_class!(
        // SAFETY: NSObject has no subclassing requirements; the target only
        // forwards its controls' actions to the component's context.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "NshStarterNativeTarget"]
        #[ivars = ComponentContext]
        struct Target;

        impl Target {
            #[unsafe(method(pressed:))]
            fn pressed(&self, _sender: &AnyObject) {
                self.ivars().emit("press", JsonValue::Null);
            }

            #[unsafe(method(switched:))]
            fn switched(&self, sender: &AnyObject) {
                // SAFETY: UISwitch's `isOn`.
                let on: bool = unsafe { msg_send![sender, isOn] };
                self.ivars().emit("change", serde_json::json!({ "on": on }));
            }

            #[unsafe(method(segmented:))]
            fn segmented(&self, sender: &AnyObject) {
                // SAFETY: UISegmentedControl's `selectedSegmentIndex`.
                let index: isize = unsafe { msg_send![sender, selectedSegmentIndex] };
                self.ivars().emit("change", serde_json::json!({ "index": index }));
            }
        }
    );

    impl Target {
        fn new(mtm: MainThreadMarker, context: ComponentContext) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(context);
            // SAFETY: NSObject's designated initializer.
            unsafe { msg_send![super(this), init] }
        }
    }

    fn class(name: &std::ffi::CStr) -> &'static AnyClass {
        AnyClass::get(name).expect("a UIKit class")
    }

    fn ns_string(text: &str) -> Retained<AnyObject> {
        let text = CString::new(text.replace('\0', "")).unwrap_or_default();
        // SAFETY: NSString's documented factory, with a NUL-terminated
        // UTF-8 buffer that outlives the call.
        unsafe { msg_send![class(c"NSString"), stringWithUTF8String: text.as_ptr()] }
    }

    fn color([r, g, b]: [f64; 3]) -> Retained<AnyObject> {
        // SAFETY: UIColor's documented factory.
        unsafe { msg_send![class(c"UIColor"), colorWithRed: r, green: g, blue: b, alpha: 1.0_f64] }
    }

    struct Control {
        kind: Kind,
        view: Retained<UIView>,
        _target: Retained<Target>,
        context: ComponentContext,
        props: Props,
    }

    impl Control {
        fn apply(&self) {
            let view: &AnyObject = &self.view;
            let props = &self.props;
            // SAFETY: each call below is the documented UIKit API of the
            // control `kind` made (checked with respondsToSelector where it
            // is newer than iOS 15).
            unsafe {
                match self.kind {
                    Kind::Button => {
                        let configs = class(c"UIButtonConfiguration");
                        let glass = sel!(glassButtonConfiguration);
                        let config: Retained<AnyObject> = match props.style.as_str() {
                            "filled" => msg_send![configs, filledButtonConfiguration],
                            "tinted" => msg_send![configs, tintedButtonConfiguration],
                            "plain" => msg_send![configs, plainButtonConfiguration],
                            "glass" if configs.responds_to(glass) => {
                                msg_send![configs, glassButtonConfiguration]
                            }
                            _ => msg_send![configs, grayButtonConfiguration],
                        };
                        let _: () = msg_send![&*config, setTitle: &*ns_string(&props.title)];
                        if let Some(symbol) = &props.symbol {
                            let image: Option<Retained<AnyObject>> = msg_send![
                                class(c"UIImage"),
                                systemImageNamed: &*ns_string(symbol)
                            ];
                            let _: () = msg_send![&*config, setImage: image.as_deref()];
                            let _: () = msg_send![&*config, setImagePadding: 6.0_f64];
                        }
                        let _: () = msg_send![&*config, setCornerStyle: 4_isize];
                        let _: () = msg_send![view, setConfiguration: &*config];
                        if let Some(tint) = props.tint {
                            let _: () = msg_send![view, setTintColor: &*color(tint)];
                        }
                    }
                    Kind::Switch => {
                        if let Some(tint) = props.tint {
                            let _: () = msg_send![view, setOnTintColor: &*color(tint)];
                        }
                    }
                    Kind::Segmented => {
                        let _: () = msg_send![view, removeAllSegments];
                        for (at, item) in props.items.iter().enumerate() {
                            let _: () = msg_send![
                                view,
                                insertSegmentWithTitle: &*ns_string(item),
                                atIndex: at,
                                animated: false
                            ];
                        }
                        let _: () = msg_send![view, setSelectedSegmentIndex: props.selected];
                        if let Some(tint) = props.tint {
                            let _: () = msg_send![view, setSelectedSegmentTintColor: &*color(tint)];
                        }
                    }
                }
                let size: CGSize = msg_send![view, intrinsicContentSize];
                self.context
                    .set_size(size.width.max(0.0) as f32, size.height.max(0.0) as f32);
            }
        }
    }

    impl NativeComponent for Control {
        fn view(&self) -> &UIView {
            &self.view
        }

        fn set_prop(&mut self, name: &str, value: Option<&JsonValue>) {
            let view: &AnyObject = &self.view;
            match (self.kind, name) {
                (Kind::Switch, "on") => {
                    let on = value.and_then(JsonValue::as_bool).unwrap_or_default();
                    // SAFETY: UISwitch's `setOn:animated:`.
                    unsafe { msg_send![view, setOn: on, animated: true] }
                }
                (Kind::Segmented, "selected") => {
                    self.props.take(name, value);
                    // SAFETY: UISegmentedControl's `setSelectedSegmentIndex:`.
                    unsafe { msg_send![view, setSelectedSegmentIndex: self.props.selected] }
                }
                _ => {
                    if self.props.take(name, value) {
                        self.apply();
                    }
                }
            }
        }
    }

    fn make(kind: Kind, context: ComponentContext) -> Box<dyn NativeComponent> {
        let mtm = MainThreadMarker::new().expect("components are made on the main thread");
        let target = Target::new(mtm, context.clone());
        let (name, action, events): (&std::ffi::CStr, Sel, usize) = match kind {
            Kind::Button => (c"UIButton", sel!(pressed:), PRIMARY_ACTION),
            Kind::Switch => (c"UISwitch", sel!(switched:), VALUE_CHANGED),
            Kind::Segmented => (c"UISegmentedControl", sel!(segmented:), VALUE_CHANGED),
        };
        // SAFETY: the control's designated initializer, then UIControl's
        // documented target-action registration.
        let control: Retained<UIView> = unsafe {
            let control: Retained<UIView> = msg_send![msg_send![class(name), alloc], init];
            let _: () = msg_send![
                &*control,
                addTarget: &*target,
                action: action,
                forControlEvents: events
            ];
            control
        };
        let component = Control {
            kind,
            view: control,
            _target: target,
            context,
            props: Props::default(),
        };
        component.apply();
        Box::new(component)
    }

    pub fn register(components: &Components) {
        for (name, kind) in [
            (BUTTON, Kind::Button),
            (SWITCH, Kind::Switch),
            (SEGMENTED, Kind::Segmented),
        ] {
            components.register(
                name,
                Rc::new(move |context: ComponentContext| make(kind, context)),
            );
        }
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::{ffi::CString, rc::Rc};

    use nsh_core::JsonValue;
    use nsh_platform_macos::{
        ComponentContext, Components, NativeComponent,
        objc2::{
            DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
            rc::Retained,
            runtime::{AnyClass, AnyObject, NSObject, Sel},
            sel,
        },
        objc2_app_kit::NSView,
        objc2_foundation::NSSize,
    };

    use super::{BUTTON, Kind, Props, SEGMENTED, SWITCH};

    define_class!(
        // SAFETY: NSObject has no subclassing requirements; the target only
        // forwards its controls' actions to the component's context.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "NshStarterNativeTarget"]
        #[ivars = ComponentContext]
        struct Target;

        impl Target {
            #[unsafe(method(pressed:))]
            fn pressed(&self, _sender: &AnyObject) {
                self.ivars().emit("press", JsonValue::Null);
            }

            #[unsafe(method(switched:))]
            fn switched(&self, sender: &AnyObject) {
                // SAFETY: NSSwitch's `state` (NSControlStateValueOn is 1).
                let state: isize = unsafe { msg_send![sender, state] };
                self.ivars()
                    .emit("change", serde_json::json!({ "on": state == 1 }));
            }

            #[unsafe(method(segmented:))]
            fn segmented(&self, sender: &AnyObject) {
                // SAFETY: NSSegmentedControl's `selectedSegment`.
                let index: isize = unsafe { msg_send![sender, selectedSegment] };
                self.ivars().emit("change", serde_json::json!({ "index": index }));
            }
        }
    );

    impl Target {
        fn new(mtm: MainThreadMarker, context: ComponentContext) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(context);
            // SAFETY: NSObject's designated initializer.
            unsafe { msg_send![super(this), init] }
        }
    }

    fn class(name: &std::ffi::CStr) -> &'static AnyClass {
        AnyClass::get(name).expect("an AppKit class")
    }

    fn ns_string(text: &str) -> Retained<AnyObject> {
        let text = CString::new(text.replace('\0', "")).unwrap_or_default();
        // SAFETY: NSString's documented factory, with a NUL-terminated
        // UTF-8 buffer that outlives the call.
        unsafe { msg_send![class(c"NSString"), stringWithUTF8String: text.as_ptr()] }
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

    struct Control {
        kind: Kind,
        view: Retained<NSView>,
        _target: Retained<Target>,
        context: ComponentContext,
        props: Props,
    }

    impl Control {
        fn apply(&self) {
            let view: &AnyObject = &self.view;
            let props = &self.props;
            // SAFETY: each call is the documented AppKit API of the control
            // `kind` made (macOS 11 and later).
            unsafe {
                match self.kind {
                    Kind::Button => {
                        let _: () = msg_send![view, setTitle: &*ns_string(&props.title)];
                        let _: () = msg_send![view, setBezelStyle: 1_usize];
                        let _: () = msg_send![view, setBordered: props.style != "plain"];
                        let tint = props.tint.map(color);
                        let none: Option<&AnyObject> = None;
                        match (props.style.as_str(), tint.as_deref()) {
                            ("filled", Some(tint)) => {
                                let _: () = msg_send![view, setBezelColor: tint];
                                let _: () = msg_send![view, setContentTintColor: none];
                            }
                            ("tinted" | "plain", Some(tint)) => {
                                let _: () = msg_send![view, setBezelColor: none];
                                let _: () = msg_send![view, setContentTintColor: tint];
                            }
                            _ => {
                                let _: () = msg_send![view, setBezelColor: none];
                                let _: () = msg_send![view, setContentTintColor: none];
                            }
                        }
                        if let Some(symbol) = &props.symbol {
                            let none: Option<&AnyObject> = None;
                            let image: Option<Retained<AnyObject>> = msg_send![
                                class(c"NSImage"),
                                imageWithSystemSymbolName: &*ns_string(symbol),
                                accessibilityDescription: none
                            ];
                            let _: () = msg_send![view, setImage: image.as_deref()];
                            let _: () = msg_send![view, setImagePosition: 7_usize];
                        }
                    }
                    Kind::Switch => {}
                    Kind::Segmented => {
                        let count: isize = msg_send![view, segmentCount];
                        if count as usize != props.items.len() {
                            let _: () =
                                msg_send![view, setSegmentCount: props.items.len() as isize];
                        }
                        for (at, item) in props.items.iter().enumerate() {
                            let _: () = msg_send![
                                view,
                                setLabel: &*ns_string(item),
                                forSegment: at as isize
                            ];
                        }
                        let _: () = msg_send![view, setSelectedSegment: props.selected];
                        if let Some(tint) = props.tint {
                            let _: () =
                                msg_send![view, setSelectedSegmentBezelColor: &*color(tint)];
                        }
                    }
                }
                let size: NSSize = msg_send![view, fittingSize];
                self.context
                    .set_size(size.width.max(0.0) as f32, size.height.max(0.0) as f32);
            }
        }
    }

    impl NativeComponent for Control {
        fn view(&self) -> Retained<NSView> {
            self.view.clone()
        }

        fn set_prop(&mut self, name: &str, value: Option<&JsonValue>) {
            let view: &AnyObject = &self.view;
            match (self.kind, name) {
                (Kind::Switch, "on") => {
                    let on = value.and_then(JsonValue::as_bool).unwrap_or_default();
                    // SAFETY: NSSwitch's `setState:`.
                    unsafe { msg_send![view, setState: isize::from(on)] }
                }
                (Kind::Segmented, "selected") => {
                    self.props.take(name, value);
                    // SAFETY: NSSegmentedControl's `setSelectedSegment:`.
                    unsafe { msg_send![view, setSelectedSegment: self.props.selected] }
                }
                _ => {
                    if self.props.take(name, value) {
                        self.apply();
                    }
                }
            }
        }
    }

    fn make(kind: Kind, context: ComponentContext) -> Box<dyn NativeComponent> {
        let mtm = MainThreadMarker::new().expect("components are made on the main thread");
        let target = Target::new(mtm, context.clone());
        let (name, action): (&std::ffi::CStr, Sel) = match kind {
            Kind::Button => (c"NSButton", sel!(pressed:)),
            Kind::Switch => (c"NSSwitch", sel!(switched:)),
            Kind::Segmented => (c"NSSegmentedControl", sel!(segmented:)),
        };
        // SAFETY: the control's initializer, then NSControl's documented
        // target and action.
        let control: Retained<NSView> = unsafe {
            let control: Retained<NSView> = msg_send![msg_send![class(name), alloc], init];
            let _: () = msg_send![&*control, setTarget: &*target];
            let _: () = msg_send![&*control, setAction: action];
            if kind == Kind::Segmented {
                let _: () = msg_send![&*control, setTrackingMode: 0_usize];
            }
            control
        };
        let component = Control {
            kind,
            view: control,
            _target: target,
            context,
            props: Props::default(),
        };
        component.apply();
        Box::new(component)
    }

    pub fn register(components: &Components) {
        for (name, kind) in [
            (BUTTON, Kind::Button),
            (SWITCH, Kind::Switch),
            (SEGMENTED, Kind::Segmented),
        ] {
            components.register(
                name,
                Rc::new(move |context: ComponentContext| make(kind, context)),
            );
        }
    }
}
