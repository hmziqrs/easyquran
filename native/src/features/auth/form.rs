use std::collections::BTreeMap;

use eq_core::{
    api::{ApiError, BanNotice, ErrorKind},
    i18n::{self, Key, keys},
};
use nsh_core::{element::AnyElement, prelude::*};

use crate::{
    shell::{nav, routes::Route},
    stores::locale::{locale, t},
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        field::{field, field_message, invalid_when},
        layout::{page_body, page_insets},
        text::{muted, page_intro},
        tokens,
    },
};

pub mod copy {
    use eq_core::i18n::{Key, keys};

    pub const CREDENTIAL_FAILURE: Key = keys::AUTH_CREDENTIAL_FAILURE;
    pub const RESET_CODE_SENT: Key = keys::AUTH_RESET_CODE_SENT;
    pub const ALREADY_SIGNED_IN_RESET: Key = keys::AUTH_ALREADY_SIGNED_IN_RESET;
    pub const ACCOUNT_EXISTS_RESEND: Key = keys::AUTH_ACCOUNT_EXISTS_RESEND;
    pub const VERIFY_EMAIL_NEXT: Key = keys::AUTH_VERIFY_EMAIL_NEXT;
    pub const TWO_FA_NEXT: Key = keys::AUTH_TOTP_SUBHEADING;
    pub const GENERIC_TRY_AGAIN: Key = keys::AUTH_GENERIC_TRY_AGAIN;
    pub const NETWORK_ERROR: Key = keys::AUTH_NETWORK_ERROR;
    pub const RATE_LIMIT: Key = keys::AUTH_RATE_LIMIT;
    pub const RATE_LIMIT_SECONDS: Key = keys::AUTH_RATE_LIMIT_SECONDS;
    pub const SIGN_IN_EXPIRED: Key = keys::AUTH_SIGN_IN_EXPIRED;
    pub const INVALID_TOTP: Key = keys::AUTH_INVALID_TOTP;
    pub const SESSION_EXPIRED: Key = keys::AUTH_SESSION_EXPIRED;
    pub const RESET_EXPIRED: Key = keys::AUTH_RESET_EXPIRED;
    pub const CONFIRM_MISMATCH_SERVER: Key = keys::AUTH_CONFIRM_MISMATCH_SERVER;
}

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    Key(Key),
    KeyArgs(Key, Vec<(&'static str, String)>),
    Text(String),
}

impl Msg {
    pub fn show(&self) -> SharedString {
        match self {
            Msg::Key(key) => SharedString::from(i18n::tr(locale(), *key)),
            Msg::KeyArgs(key, args) => {
                let args: Vec<(&str, i18n::Arg<'_>)> = args
                    .iter()
                    .map(|(name, value)| (*name, value.as_str().into()))
                    .collect();
                SharedString::from(i18n::tr_args(locale(), *key, &args))
            }
            Msg::Text(text) => SharedString::from(text.clone()),
        }
    }
}

pub enum Failure {
    Banned(BanNotice),
    Fields(BTreeMap<String, String>),
    Message(Msg),
}

pub fn failure(error: &ApiError, fields: &[&str]) -> Failure {
    match error.classify(fields) {
        ErrorKind::Banned(notice) => Failure::Banned(notice),
        ErrorKind::Field(map) => Failure::Fields(map),
        ErrorKind::Transport => Failure::Message(Msg::Key(copy::NETWORK_ERROR)),
        ErrorKind::RateLimited {
            retry_after: Some(secs),
        } if secs > 0 => Failure::Message(Msg::KeyArgs(
            copy::RATE_LIMIT_SECONDS,
            vec![("seconds", secs.to_string())],
        )),
        ErrorKind::RateLimited { .. } => Failure::Message(Msg::Key(copy::RATE_LIMIT)),
        ErrorKind::Server => Failure::Message(Msg::Key(copy::GENERIC_TRY_AGAIN)),
        ErrorKind::VerifiedOnly => Failure::Message(Msg::Key(copy::VERIFY_EMAIL_NEXT)),
        ErrorKind::Credential => Failure::Message(Msg::Key(copy::CREDENTIAL_FAILURE)),
        ErrorKind::Other => Failure::Message(
            error
                .http()
                .and_then(|e| e.message.clone())
                .map_or(Msg::Key(copy::GENERIC_TRY_AGAIN), Msg::Text),
        ),
    }
}

#[derive(Clone, Copy)]
pub struct FormState {
    pub submitted: Signal<bool>,
    pub server: Signal<BTreeMap<String, String>>,
    pub pending: Signal<bool>,
    pub error: Signal<Option<Msg>>,
    pub notice: Signal<Option<Msg>>,
}

impl Default for FormState {
    fn default() -> Self {
        Self::new()
    }
}

impl FormState {
    pub fn new() -> Self {
        Self {
            submitted: signal(false),
            server: signal(BTreeMap::new()),
            pending: signal(false),
            error: signal(None),
            notice: signal(None),
        }
    }

    pub fn begin(self) {
        self.server.set(BTreeMap::new());
        self.error.set(None);
        self.notice.set(None);
    }

    pub fn reset(self) {
        self.submitted.set(false);
        self.pending.set(false);
        self.begin();
    }

    pub fn fail(self, failure: Failure) {
        match failure {
            Failure::Fields(map) => self.server.set(map),
            Failure::Message(msg) => self.error.set(Some(msg)),
            Failure::Banned(_) => self.error.set(Some(Msg::Key(copy::GENERIC_TRY_AGAIN))),
        }
    }

    pub fn validate(self, errors: &[Option<Key>]) -> bool {
        self.submitted.set(true);
        errors.iter().all(Option::is_none)
    }
}

pub fn auth_field(
    form: FormState,
    name: &'static str,
    label: impl IntoReactive<SharedString>,
    hint: Option<Key>,
    value: Signal<String>,
    input: Input,
    rule: impl Fn() -> Option<Key> + Copy + 'static,
) -> AnyElement {
    effect(move || {
        value.with(|_| ());
        if form.server.with_untracked(|m| m.contains_key(name)) {
            form.server.update(|m| {
                m.remove(name);
            });
        }
    });
    let error = move || -> Option<Msg> {
        if form.submitted.get()
            && let Some(key) = rule()
        {
            return Some(Msg::Key(key));
        }
        form.server.with(|m| m.get(name).cloned()).map(Msg::Text)
    };
    let has_error = move || error().is_some();
    view()
        .flex_col()
        .gap_1p5()
        .child(field(
            label,
            invalid_when(input.disabled(move || form.pending.get()), has_error),
        ))
        .child(
            when(has_error, move || {
                field_message(
                    move || error().map(|m| m.show()).unwrap_or_default(),
                    || true,
                )
            })
            .otherwise(move || match hint {
                Some(key) => field_message(t(key), || false).into_element(),
                None => view().into_element(),
            }),
        )
        .into_element()
}

pub fn error_line(message: Signal<Option<Msg>>) -> impl IntoElement {
    when(
        move || message.with(Option::is_some),
        move || {
            text(move || message.get().map(|m| m.show()).unwrap_or_default())
                .text_sm()
                .text_color(tokens::danger)
        },
    )
}

pub fn notice_line(message: Signal<Option<Msg>>) -> impl IntoElement {
    when(
        move || message.with(Option::is_some),
        move || {
            text(move || message.get().map(|m| m.show()).unwrap_or_default())
                .text_sm()
                .text_color(tokens::success)
        },
    )
}

pub fn heading(
    title: impl Fn() -> SharedString + 'static,
    summary: impl Fn() -> SharedString + 'static,
) -> impl IntoElement {
    page_intro(title, summary)
}

pub fn submit_button(
    label: impl Fn() -> SharedString + 'static,
    pending: Signal<bool>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let please_wait = t(keys::AUTH_PLEASE_WAIT);
    button_with(
        move || {
            if pending.get() {
                return please_wait();
            }
            label()
        },
        ButtonVariant::Primary,
        ButtonSize::Large,
        move || pending.get(),
        None,
        on_press,
    )
}

pub fn quiet_action(
    label: impl Fn() -> SharedString + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    button_with(
        label,
        ButtonVariant::Ghost,
        ButtonSize::Small,
        false,
        None,
        on_press,
    )
}

pub fn footer_line(
    prompt: impl Fn() -> SharedString + 'static,
    action: impl IntoElement,
) -> impl IntoElement {
    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_center()
        .gap_1()
        .child(muted(prompt))
        .child(action)
}

pub fn auth_screen(content: impl IntoElement) -> impl IntoElement {
    scroll()
        .flex_1()
        .content_inset(page_insets(0.0))
        .keyboard_dismiss_mode(KeyboardDismissMode::Interactive)
        .on_press(dismiss_keyboard)
        .child(
            view()
                .w_full()
                .items_center()
                .on_press(dismiss_keyboard)
                .child(
                    page_body()
                        .max_w(px(400.0))
                        .gap_4()
                        .when(is_desktop(), |v| v.pt_10())
                        .child(content),
                ),
        )
}

pub fn replace_top(route: Route) {
    nav::pop();
    nav::push(route);
}

pub fn after_sign_in(verified: bool) {
    if !verified {
        replace_top(Route::VerifyEmail);
        return;
    }
    if nav::depth() > 1 {
        nav::pop();
        return;
    }
    nav::open(Route::SurahIndex);
}

const PASSWORD_MIN: usize = 12;
const PASSWORD_MAX: usize = 256;
const EMAIL_CODE_LEN: usize = 8;
const NAME_MAX: usize = 120;

fn js_len(value: &str) -> usize {
    value.encode_utf16().count()
}

pub fn is_email(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    let local_ok = !local.is_empty()
        && local
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '%' | '+' | '-'));
    let domain_chars = domain
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'));
    let Some((host, tld)) = domain.rsplit_once('.') else {
        return false;
    };
    local_ok
        && domain_chars
        && !host.is_empty()
        && !tld.is_empty()
        && tld.chars().all(|c| c.is_ascii_alphabetic())
}

pub fn email_rule(value: &str) -> Option<Key> {
    let value = value.trim();
    if value.is_empty() {
        return Some(keys::AUTH_ERROR_EMAIL_REQUIRED);
    }
    if !is_email(value) {
        return Some(keys::AUTH_ERROR_EMAIL_INVALID);
    }
    None
}

pub fn password_rule(value: &str) -> Option<Key> {
    if value.is_empty() {
        return Some(keys::AUTH_ERROR_PASSWORD_REQUIRED);
    }
    if js_len(value) < PASSWORD_MIN {
        return Some(keys::AUTH_ERROR_PASSWORD_MIN);
    }
    if js_len(value) > PASSWORD_MAX {
        return Some(keys::AUTH_ERROR_PASSWORD_MAX);
    }
    None
}

pub fn confirm_rule(password: &str, confirm: &str) -> Option<Key> {
    if confirm.is_empty() {
        return Some(keys::AUTH_ERROR_CONFIRM_REQUIRED);
    }
    if password_rule(password).is_none() && password != confirm {
        return Some(keys::AUTH_ERROR_CONFIRM_MISMATCH);
    }
    None
}

pub fn six_digit_rule(value: &str) -> Option<Key> {
    let value = value.trim();
    if value.is_empty() {
        return Some(keys::AUTH_ERROR_CODE_REQUIRED);
    }
    if value.len() != 6 || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Some(keys::AUTH_ERROR_CODE_DIGITS);
    }
    None
}

pub fn email_code_rule(value: &str) -> Option<Key> {
    let value = value.trim();
    if value.is_empty() {
        return Some(keys::AUTH_ERROR_CODE_REQUIRED);
    }
    if js_len(value) != EMAIL_CODE_LEN {
        return Some(keys::AUTH_ERROR_CODE_LENGTH_8);
    }
    None
}

pub fn name_rule(value: &str) -> Option<Key> {
    let value = value.trim();
    if value.is_empty() {
        return Some(keys::AUTH_ERROR_NAME_REQUIRED);
    }
    if js_len(value) > NAME_MAX {
        return Some(keys::AUTH_ERROR_NAME_MAX);
    }
    None
}

pub fn date_of_birth_rule(value: &str) -> Option<Key> {
    if value.is_empty() {
        return Some(keys::AUTH_ERROR_DOB_REQUIRED);
    }
    if !is_past_date(value) {
        return Some(keys::AUTH_ERROR_DOB_INVALID);
    }
    None
}

fn is_past_date(value: &str) -> bool {
    let shaped = value.len() == 10
        && value.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        });
    if !shaped {
        return false;
    }
    let Ok(date) = chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d") else {
        return false;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let today = i64::try_from(now)
        .ok()
        .and_then(|secs| chrono::DateTime::from_timestamp(secs, 0))
        .map(|d| d.date_naive());
    today.is_some_and(|today| date <= today)
}
