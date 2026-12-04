use eq_core::{api::types::ReportBody, i18n::keys};
use nsh_core::{element::AnyElement, prelude::*};
use nsh_form::{BindField, SubmitError, field as form_field, use_form};

use crate::{
    app::auth_store,
    features::auth::form::auth_screen,
    stores::locale::{t, t_args, tr},
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        field::{field, field_message, invalid_when, multiline_field_frame, text_field_frame},
        select::{choice, select_field},
        text::{muted, page_heading},
        tokens,
    },
};

const DETAILS_MAX: usize = 2000;

const REASONS: [&str; 9] = [
    "spam",
    "harassment",
    "hate",
    "sexual",
    "violence",
    "copyright",
    "csam",
    "threat",
    "other",
];

fn is_target_id(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    (1..=10).contains(&bytes.len()) && bytes[0] != b'0' && bytes.iter().all(u8::is_ascii_digit)
}

fn too_long(details: &str) -> bool {
    details.trim().encode_utf16().count() > DETAILS_MAX
}

#[derive(Clone, Default, PartialEq)]
struct ReportDraft {
    target_id: String,
    details: String,
    contact: String,
}

fn alert(key: eq_core::i18n::Key) -> impl IntoElement {
    text(t(key)).text_sm().text_color(tokens::danger)
}

pub fn page() -> impl IntoElement {
    auth_screen(
        view()
            .flex_col()
            .gap_4()
            .on_press(dismiss_keyboard)
            .child(page_heading(t(keys::REPORT_HEADING)))
            .child(report_form()),
    )
}

fn report_form() -> AnyElement {
    let auth = auth_store();
    let form = use_form(ReportDraft::default());
    let kind = signal(Some(SharedString::from("post")));
    let reason = signal(Some(SharedString::from("spam")));
    let target_id = form_field!(form, target_id).on_submit(|value, _| {
        (!is_target_id(value.trim())).then(|| tr(keys::REPORT_INVALID_TARGET).to_owned())
    });
    let details = form_field!(form, details)
        .on_submit(|value, _| too_long(value).then(|| tr(keys::READER_REPORT_TOO_LONG).to_owned()));
    let contact = form_field!(form, contact);
    let target_invalid = move || target_id.error().is_some();
    let details_invalid = move || details.error().is_some();
    let target_message = move || {
        if target_invalid() {
            return t(keys::REPORT_INVALID_TARGET)();
        }
        t(keys::REPORT_TARGET_ID_HELP)()
    };
    when(
        move || form.is_submit_successful(),
        || body_text(keys::REPORT_SUCCESS),
    )
    .otherwise(move || {
        let details_message = t_args(keys::READER_REPORT_TOO_LONG, || {
            vec![("max", (DETAILS_MAX as i64).into())]
        });
        let kind_items = vec![
            choice("post", tr(keys::REPORT_TARGET_POST)),
            choice("comment", tr(keys::REPORT_TARGET_COMMENT)),
        ];
        let reason_items = REASONS
            .iter()
            .map(|reason| choice(reason, reason_title(reason)))
            .collect::<Vec<_>>();
        view()
            .flex_col()
            .gap_4()
            .child(muted(t(keys::REPORT_INTRO)))
            .child(field(
                t(keys::REPORT_TARGET_KIND_LABEL),
                select_field("kind", kind_items, kind, ""),
            ))
            .child(
                view()
                    .flex_col()
                    .gap_1p5()
                    .child(field(
                        t(keys::REPORT_TARGET_ID_LABEL),
                        invalid_when(
                            target_id
                                .bind(text_field_frame(""))
                                .label(t(keys::REPORT_TARGET_ID_LABEL))
                                .keyboard_type(KeyboardType::Number)
                                .auto_correct(false),
                            target_invalid,
                        ),
                    ))
                    .child(field_message(target_message, target_invalid)),
            )
            .child(field(
                t(keys::REPORT_REASON_LABEL),
                select_field("reason", reason_items, reason, ""),
            ))
            .child(
                view()
                    .flex_col()
                    .gap_1p5()
                    .child(field(
                        t(keys::REPORT_DETAILS_LABEL),
                        invalid_when(
                            details
                                .bind(multiline_field_frame(""))
                                .label(t(keys::REPORT_DETAILS_LABEL)),
                            details_invalid,
                        ),
                    ))
                    .child(field_message(details_message, details_invalid)),
            )
            .child(field(
                t(keys::REPORT_CONTACT_LABEL),
                contact
                    .bind(text_field_frame(""))
                    .label(t(keys::REPORT_CONTACT_LABEL))
                    .keyboard_type(KeyboardType::Email)
                    .auto_capitalize(AutoCapitalize::None)
                    .auto_correct(false),
            ))
            .child(when(
                move || form.error().is_some(),
                || alert(keys::REPORT_ERROR),
            ))
            .child(view().flex_row().child(button_with(
                move || {
                    if form.error().is_some() {
                        return t(keys::SEARCH_RETRY)();
                    }
                    t(keys::REPORT_SUBMIT)()
                },
                ButtonVariant::Primary,
                ButtonSize::Medium,
                move || form.is_submitting(),
                None,
                move || {
                    let kind = kind.get_untracked();
                    let reason = reason.get_untracked();
                    form.handle_submit(move |draft: ReportDraft| async move {
                        let failed = || SubmitError::form(tr(keys::REPORT_ERROR));
                        let client = auth.client().ok_or_else(failed)?;
                        let details = Some(draft.details.trim())
                            .filter(|d| !d.is_empty())
                            .map(str::to_owned);
                        let contact_email = Some(draft.contact.trim())
                            .filter(|c| !c.is_empty())
                            .map(str::to_lowercase);
                        let body = ReportBody {
                            target_kind: kind.map_or_else(|| "post".to_owned(), |k| k.to_string()),
                            target_id: draft.target_id.trim().to_owned(),
                            reason: reason.map_or_else(|| "other".to_owned(), |r| r.to_string()),
                            details,
                            contact_email,
                        };
                        client.report_submit(&body).await.map_err(|_| failed())
                    });
                },
            )))
    })
    .into_element()
}

fn body_text(key: eq_core::i18n::Key) -> impl IntoElement {
    crate::ui::text::body(t(key))
}

fn reason_title(reason: &str) -> &'static str {
    tr(match reason {
        "spam" => keys::REPORT_REASON_SPAM,
        "harassment" => keys::REPORT_REASON_HARASSMENT,
        "hate" => keys::REPORT_REASON_HATE,
        "sexual" => keys::REPORT_REASON_SEXUAL,
        "violence" => keys::REPORT_REASON_VIOLENCE,
        "copyright" => keys::REPORT_REASON_COPYRIGHT,
        "csam" => keys::REPORT_REASON_CSAM,
        "threat" => keys::REPORT_REASON_THREAT,
        _ => keys::REPORT_REASON_OTHER,
    })
}
