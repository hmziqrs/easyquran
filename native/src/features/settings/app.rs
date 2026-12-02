//! App (PARITY J5, K4; web `AppSection.svelte`, `update.svelte.ts`,
//! `UpdateToast.svelte`): installed and latest version, the update status,
//! "Check for updates", and the update-available toast.
//!
//! Updates come from `nsh-updater`: the packaged app carries its updater
//! config (`nsh-updater.json`, written by `nsh package` from `nsh.json`'s
//! `"updater"`); the manifest is fetched over the app's transport and
//! `Config::check` decides. Without that config (a development build, or a
//! package made with no `"updater"`) the status stays unknown. Applying
//! opens the release asset; installing in place is not wired.

use eq_core::{
    i18n::keys,
    net::{Request, Transport},
};
use nsh_base::theme;
use nsh_core::{element::AnyElement, prelude::*};

use super::{
    groups,
    kit::{Tone, action_row, group, group_note},
    section_frame,
};
use crate::{
    features::downloads::rows::{caption, label_value, row_frame, row_label},
    services::transport::NshTransport,
    shell::routes::SettingsSection,
    stores::locale::{t, tr},
    ui::{
        button::{ButtonSize, ButtonVariant, button_with, icon_button},
        text::{TextRole, role},
        tokens,
    },
};

#[derive(Clone, Default)]
struct Update {
    checking: bool,
    /// The packaged version, once the updater config is read.
    packaged: Option<String>,
    /// The newest version the manifest offers (this one when up to date).
    latest: Option<String>,
    /// A newer build for this machine: `(version, url)`.
    available: Option<(String, String)>,
    /// The version the toast was dismissed for.
    dismissed: Option<String>,
    /// The last check found no answer (a bad config, the network or the feed).
    failed: bool,
    /// The package carries no updater config.
    unconfigured: bool,
}

enum Failure {
    Unconfigured,
    Failed,
}

fn state() -> Signal<Update> {
    global::<Update>()
}

/// The running version (tracked).
pub fn installed_version() -> impl Fn() -> SharedString + Copy + 'static {
    || {
        state()
            .with(|u| u.packaged.clone())
            .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned())
            .into()
    }
}

/// The latest known version, empty before a check answered (tracked);
/// the page hides its row until then.
pub fn latest_version() -> SharedString {
    state()
        .with(|u| u.latest.clone())
        .unwrap_or_default()
        .into()
}

/// Whether an update check has answered with the latest version
/// (tracked); before then there is no latest version row to show.
pub fn latest_known() -> bool {
    state().with(|u| u.latest.is_some())
}

async fn fetch(url: String) -> Option<Vec<u8>> {
    match NshTransport.send(Request::get(url)).await {
        Ok(res) if (200..300).contains(&res.status) => Some(res.body),
        Ok(res) => {
            log::info!("update check: HTTP {}", res.status);
            None
        }
        Err(e) => {
            log::info!("update check: {e}");
            None
        }
    }
}

/// `update.checkNow()`.
pub fn check_now() {
    if state().with_untracked(|u| u.checking) {
        return;
    }
    state().update(|u| u.checking = true);
    spawn(async move {
        let outcome = run_check().await;
        state().update(|u| {
            u.checking = false;
            u.failed = matches!(outcome, Err(Failure::Failed));
            u.unconfigured = matches!(outcome, Err(Failure::Unconfigured));
            if let Ok((packaged, latest, available)) = outcome {
                u.packaged = Some(packaged);
                u.latest = Some(latest);
                u.available = available;
            }
        });
    });
}

type CheckOutcome = (String, String, Option<(String, String)>);

async fn run_check() -> Result<CheckOutcome, Failure> {
    let raw = match nsh_core::prelude::fetch(format!("asset:/{}", nsh_updater::CONFIG_ASSET)).await
    {
        Ok(raw) if raw.ok() => raw.body,
        Ok(raw) => {
            log::info!("update check: no updater config (HTTP {})", raw.status());
            return Err(Failure::Unconfigured);
        }
        Err(e) => {
            log::info!("update check: no updater config ({e})");
            return Err(Failure::Unconfigured);
        }
    };
    let config = match nsh_updater::Config::parse(&raw) {
        Ok(c) => c,
        Err(e) => {
            log::warn!("update check: {e}");
            return Err(Failure::Failed);
        }
    };
    if !config.has_source() {
        return Err(Failure::Unconfigured);
    }
    let manifest = fetch(config.manifest_url()).await.ok_or(Failure::Failed)?;
    let signature = match config.signature_url() {
        Some(url) => Some(fetch(url).await.ok_or(Failure::Failed)?),
        None => None,
    };
    match config.check(&manifest, signature.as_deref(), &nsh_updater::platform()) {
        Ok(Some(found)) => Ok((
            config.version.clone(),
            found.version.clone(),
            Some((found.version, found.url)),
        )),
        Ok(None) => Ok((config.version.clone(), config.version.clone(), None)),
        Err(e) => {
            log::warn!("update check: {e}");
            Err(Failure::Failed)
        }
    }
}

/// `update.apply()`: opens the new build's download.
fn apply() {
    let Some((_, url)) = state().with_untracked(|u| u.available.clone()) else {
        return;
    };
    spawn(async move {
        if !open_url(url).await {
            log::warn!("update: could not open the download");
        }
    });
}

fn status_text() -> SharedString {
    let u = state().get();
    if u.checking {
        return tr(keys::SETTINGS_APP_STATUS_CHECKING).into();
    }
    if u.available.is_some() {
        return tr(keys::SETTINGS_APP_STATUS_UPDATE_READY).into();
    }
    if u.latest.is_some() && u.latest == u.packaged {
        return tr(keys::SETTINGS_APP_STATUS_UP_TO_DATE).into();
    }
    if u.unconfigured {
        return tr(keys::NATIVE_SETTINGS_APP_NOT_CONFIGURED).into();
    }
    if u.failed {
        return tr(keys::NATIVE_SETTINGS_APP_CHECK_FAILED).into();
    }
    tr(keys::NATIVE_SETTINGS_APP_NOT_CHECKED).into()
}

pub fn section() -> AnyElement {
    let checking = move || state().with(|u| u.checking);
    let available = move || state().with(|u| u.available.is_some());
    let status_ink = move || {
        if state().with(|u| u.available.is_some()) {
            return theme().primary;
        }
        tokens::foreground_secondary()
    };
    // The latest version shows once a check answered (no placeholder
    // dash before then).
    let latest_known = computed(latest_known);
    let versions = dynamic(move || {
        let mut rows = vec![label_value(
            t(keys::SETTINGS_APP_INSTALLED),
            installed_version(),
        )];
        if latest_known.get() {
            rows.push(label_value(t(keys::SETTINGS_APP_LATEST), latest_version));
        }
        group(None, rows, None)
    });
    // Desktops: one row, the status leading and the push buttons
    // trailing (a card of bare buttons reads as an empty panel).
    if is_desktop() {
        let commands = row_frame()
            .flex_row()
            .items_center()
            .gap_4()
            .child(
                role(status_text, TextRole::Body)
                    .flex_1()
                    .min_w_0()
                    .text_color(status_ink),
            )
            .child(
                view()
                    .flex_row()
                    .flex_shrink_0()
                    .items_center()
                    .gap_2()
                    .child(when(available, || {
                        button_with(
                            t(keys::SETTINGS_APP_RELOAD_UPDATE),
                            ButtonVariant::Primary,
                            ButtonSize::Small,
                            false,
                            None,
                            apply,
                        )
                        .into_element()
                    }))
                    .child(button_with(
                        t(keys::SETTINGS_APP_CHECK_UPDATES),
                        ButtonVariant::Outline,
                        ButtonSize::Small,
                        checking,
                        None,
                        check_now,
                    )),
            )
            .into_element();
        return section_frame(
            SettingsSection::App,
            keys::SETTINGS_APP_INTRO,
            groups(vec![versions, group(None, vec![commands], None)]),
        );
    }
    // Phones: the status sits under the commands as the group's
    // footnote; the update itself is a command once one is ready.
    let status = group_note(status_text).text_color(status_ink);
    let commands = view()
        .w_full()
        .flex_col()
        .child(when(available, || {
            view()
                .w_full()
                .flex_col()
                .child(action_row(
                    t(keys::SETTINGS_APP_RELOAD_UPDATE),
                    Tone::Accent,
                    || false,
                    apply,
                ))
                .child(view().h(px(1.0)).ms(px(16.0)).bg(move || theme().border))
                .into_element()
        }))
        .child(action_row(
            t(keys::SETTINGS_APP_CHECK_UPDATES),
            Tone::Accent,
            checking,
            check_now,
        ))
        .into_element();
    section_frame(
        SettingsSection::App,
        keys::SETTINGS_APP_INTRO,
        groups(vec![versions, group(None, vec![commands], Some(status))]),
    )
}

/// The update-available toast (web `UpdateToast.svelte`): shown while a
/// newer build is available and not dismissed for that version. Checks
/// once when mounted, on the desktops. The shell mounts it once, over the
/// pages, at the top of the window.
pub fn update_toast() -> impl IntoElement {
    if is_desktop() {
        check_now();
    }
    let visible = move || {
        state().with(|u| {
            u.available
                .as_ref()
                .is_some_and(|(v, _)| u.dismissed.as_ref() != Some(v))
        })
    };
    view()
        .absolute()
        .left_0()
        .right_0()
        .top_0()
        .items_center()
        // Phones: under the status bar and the notch, not behind them.
        .when(is_desktop(), |v| v.pt_4())
        .when(!is_desktop(), |v| v.pt_safe_area_plus(px(16.0)))
        .px_3()
        .pointer_events(nsh_core::PointerEvents::BoxNone)
        .child(when(visible, || {
            view()
                .w_full()
                .max_w(px(380.0))
                .flex_row()
                .items_start()
                .gap_3()
                .p(px(14.0))
                .rounded(tokens::radius_xl)
                .border_1()
                .border_color(move || theme().border)
                .bg(tokens::surface)
                .shadow_md()
                .child(
                    view()
                        .size(px(32.0))
                        .flex_shrink_0()
                        .items_center()
                        .justify_center()
                        .rounded(tokens::radius_sm)
                        .bg(tokens::primary_soft)
                        .child(text("↑").text_color(move || theme().primary)),
                )
                .child(
                    view()
                        .flex_1()
                        .min_w_0()
                        .flex_col()
                        .gap_1p5()
                        .child(row_label(t(keys::READER_NEW_VERSION_READY)))
                        .child(caption(t(keys::READER_RELOAD_UPDATE)))
                        .child(view().flex_row().child(button_with(
                            t(keys::READER_RELOAD_OPEN_TABS),
                            ButtonVariant::Primary,
                            ButtonSize::Small,
                            false,
                            None,
                            apply,
                        ))),
                )
                .child(icon_button("✕", tr(keys::READER_DISMISS_UPDATE), || {
                    state().update(|u| u.dismissed = u.available.as_ref().map(|(v, _)| v.clone()));
                }))
                .into_element()
        }))
}
