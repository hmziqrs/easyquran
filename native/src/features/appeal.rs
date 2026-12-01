//! Ban appeal flow (PARITY I10). Contract:
//! `pub fn page(token: Option<String>) -> impl IntoElement`.
//!
//! Mirrors `web/src/routes/appeal/+page.svelte` (`None`: paste the link or
//! code from the notice email) and `appeal/[token]/+page.svelte` (the
//! statement form), with `lib/appeal/route.ts`. The token goes in the JSON
//! body only, never in a URL or a log.

use eq_core::{api::Secret, i18n::keys};
use nsh_core::{element::AnyElement, prelude::*};
use nsh_form::{BindField, SubmitError, field as form_field, use_form};

use crate::{
    app::auth_store,
    features::auth::form::auth_screen,
    shell::{nav, routes::Route},
    stores::locale::{t, tr},
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        field::{field, field_message, invalid_when, multiline_field_frame, text_field},
        text::{body, muted, page_heading},
        tokens,
    },
};

/// The API cap (`appeal_v1` `MAX_STATEMENT_CHARS`), in code points.
const MAX_STATEMENT_CHARS: usize = 2_000;

/// `APPEAL_TOKEN_PATTERN`: 32 random bytes in lowercase hex.
fn is_token(token: &str) -> bool {
    token.len() == 64
        && token
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `appealTokenFromInput`: the bare token, or the link from the email.
fn token_from_input(input: &str) -> Option<String> {
    let trimmed = input.trim();
    let candidate = match trimmed.rfind("/appeal/") {
        Some(at) => &trimmed[at + "/appeal/".len()..],
        None => trimmed,
    };
    let token = candidate.split(['/', '?', '#']).next().unwrap_or_default();
    is_token(token).then(|| token.to_owned())
}

fn alert(key: eq_core::i18n::Key) -> impl IntoElement {
    text(t(key)).text_sm().text_color(tokens::danger)
}

pub fn page(token: Option<String>) -> impl IntoElement {
    let content = match token {
        Some(token) => statement_form(token),
        None => entry_form(),
    };
    // A tap outside the field puts the keyboard away (the screen's
    // scroll already does on a drag); the controls take their own presses.
    auth_screen(
        view()
            .flex_col()
            .gap_4()
            .on_press(|| dismiss_keyboard())
            .child(page_heading(t(keys::APPEAL_PAGE_TITLE)))
            .child(content),
    )
}

fn entry_form() -> AnyElement {
    let entry = signal(String::new());
    let invalid = signal(false);
    let open = move || match token_from_input(&entry.get_untracked()) {
        Some(token) => {
            invalid.set(false);
            nav::pop();
            nav::push(Route::Appeal(Some(token)));
        }
        None => invalid.set(true),
    };
    // The hint under the field turns into the error while the entry is
    // not a link or code: one line, not a hint and an alert stacked.
    let message = move || {
        if invalid.get() {
            return t(keys::APPEAL_INVALID_LINK)();
        }
        t(keys::APPEAL_ENTRY_HELP)()
    };
    view()
        .flex_col()
        .gap_4()
        .child(muted(t(keys::APPEAL_INTRO)))
        .child(
            view()
                .flex_col()
                .gap_1p5()
                .child(field(
                    t(keys::APPEAL_ENTRY_LABEL),
                    invalid_when(
                        text_field(entry, "")
                            .auto_capitalize(AutoCapitalize::None)
                            .auto_correct(false)
                            .on_submit(move |_: &str| open()),
                        move || invalid.get(),
                    ),
                ))
                .child(field_message(message, move || invalid.get())),
        )
        .child(view().flex_row().child(button_with(
            t(keys::APPEAL_ENTRY_SUBMIT),
            ButtonVariant::Primary,
            ButtonSize::Medium,
            false,
            None,
            open,
        )))
        .into_element()
}

#[derive(Clone, Default, PartialEq)]
struct AppealDraft {
    statement: String,
}

fn statement_form(token: String) -> AnyElement {
    if !is_token(&token) {
        return alert(keys::APPEAL_INVALID_LINK).into_element();
    }
    let token = Secret::new(token);
    let auth = auth_store();
    let form = use_form(AppealDraft::default());
    let statement = form_field!(form, statement).on_submit(|value, _| {
        let length = value.trim().chars().count();
        (length == 0 || length > MAX_STATEMENT_CHARS)
            .then(|| tr(keys::APPEAL_STATEMENT_INVALID).to_owned())
    });
    let invalid = move || statement.error().is_some();
    when(
        move || form.is_submit_successful(),
        || body(t(keys::APPEAL_RECEIVED)),
    )
    .otherwise(move || {
        let token = token.clone();
        let message = move || {
            if invalid() {
                return t(keys::APPEAL_STATEMENT_INVALID)();
            }
            t(keys::APPEAL_STATEMENT_HELP)()
        };
        view()
            .flex_col()
            .gap_4()
            .child(
                view()
                    .flex_col()
                    .gap_1p5()
                    .child(field(
                        t(keys::APPEAL_STATEMENT_LABEL),
                        invalid_when(statement.bind(multiline_field_frame("")), invalid),
                    ))
                    .child(field_message(message, invalid)),
            )
            .child(when(
                move || form.error().is_some(),
                || alert(keys::APPEAL_ERROR),
            ))
            .child(view().flex_row().child(button_with(
                move || {
                    if form.is_submitting() {
                        return t(keys::APPEAL_SENDING)();
                    }
                    t(keys::APPEAL_SUBMIT)()
                },
                ButtonVariant::Primary,
                ButtonSize::Medium,
                move || form.is_submitting(),
                None,
                move || {
                    let token = token.clone();
                    form.handle_submit(move |draft: AppealDraft| async move {
                        let failed = || SubmitError::form(tr(keys::APPEAL_ERROR));
                        let client = auth.client().ok_or_else(failed)?;
                        match client.appeal_submit(&token, draft.statement.trim()).await {
                            Ok(_) => {
                                statement.set(String::new());
                                Ok(())
                            }
                            Err(err) if err.status() == 400 => Err(SubmitError::field(
                                "statement",
                                tr(keys::APPEAL_STATEMENT_INVALID),
                            )),
                            Err(_) => Err(failed()),
                        }
                    });
                },
            )))
    })
    .into_element()
}
