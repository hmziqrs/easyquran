//! The shell's typed routes: one page each, their keys and labels, and the
//! deep-link paths they answer to. Every page is mounted through
//! [`Route::page`], so a new route is one variant plus its arms here.
//!
//! `Route` is not `Copy` (reader targets carry translation names): clone it
//! into closures, compare by reference, iterate the static lists with
//! `.iter().cloned()`.
//!
//! Labels come from the shared catalogue (`Route::label_key`).

use eq_core::i18n::{Key, keys};
use nsh_core::{element::AnyElement, prelude::*};

pub use eq_core::routes::{ReaderLink, ReaderMode, ReaderScope, ReaderTarget, TranslationRef};

use crate::features;

/// A section of the settings page (PARITY J1-J8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsSection {
    Storage,
    Appearance,
    Reading,
    App,
    Privacy,
    Data,
    Account,
}

impl SettingsSection {
    /// Every section, in the settings page's order.
    pub const ALL: [SettingsSection; 7] = [
        SettingsSection::Storage,
        SettingsSection::Appearance,
        SettingsSection::Reading,
        SettingsSection::App,
        SettingsSection::Privacy,
        SettingsSection::Data,
        SettingsSection::Account,
    ];

    /// The path segment (`settings/<slug>`).
    pub fn slug(self) -> &'static str {
        match self {
            SettingsSection::Storage => "storage",
            SettingsSection::Appearance => "appearance",
            SettingsSection::Reading => "reading",
            SettingsSection::App => "app",
            SettingsSection::Privacy => "privacy",
            SettingsSection::Data => "data",
            SettingsSection::Account => "account",
        }
    }

    /// The section a slug names.
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.slug() == slug)
    }
}

/// The routes the shell answers to, `Home` the stack's root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Home,
    SurahIndex,
    JuzIndex,
    PagesIndex,
    /// A reader target with the link's `?mode=` and `?more=`.
    Reader(ReaderLink),
    Search,
    Bookmarks,
    Yours,
    YoursCard(String),
    Azkar,
    Zikr {
        slug: String,
        translation: Option<TranslationRef>,
    },
    DailyAyah,
    Downloads,
    Settings(SettingsSection),
    /// Phones: the settings' own root, a list of the sections, each
    /// pushed as its page (iOS Settings' shape).
    SettingsHome,
    Account,
    Login,
    Register,
    VerifyEmail,
    ForgotPassword,
    Totp,
    Appeal(Option<String>),
    Report,
    /// `/newsletter/confirm#email=…&token=…`.
    NewsletterConfirm {
        email: String,
        token: String,
    },
    About,
    Faq,
    Contact,
    Privacy,
    Terms,
    Diagnostics,
    /// A link of the app that names no page, or a reader / zikr target
    /// that does not exist (web `+error.svelte` 404). Holds the path.
    NotFound(String),
}

impl Route {
    /// The pages the phone's tab bar holds, in its order.
    pub const TABS: [Route; 5] = [
        Route::Home,
        Route::SurahIndex,
        Route::Search,
        Route::Bookmarks,
        Route::Yours,
    ];

    /// The desktop sidebar's rows, in order.
    pub const SIDEBAR: [Route; 10] = [
        Route::Home,
        Route::SurahIndex,
        Route::JuzIndex,
        Route::PagesIndex,
        Route::Search,
        Route::Bookmarks,
        Route::Yours,
        Route::Azkar,
        Route::Downloads,
        Route::Settings(SettingsSection::Storage),
    ];

    /// Every destination the palette and the desktop "Go" menu offer: the
    /// sidebar's, then the pages reached from elsewhere. Routes that need
    /// data (a reader target, a card id, a token) are not destinations.
    pub const DESTINATIONS: [Route; 18] = [
        Route::Home,
        Route::SurahIndex,
        Route::JuzIndex,
        Route::PagesIndex,
        Route::Search,
        Route::Bookmarks,
        Route::Yours,
        Route::Azkar,
        Route::DailyAyah,
        Route::Downloads,
        Route::Settings(SettingsSection::Storage),
        Route::Account,
        Route::About,
        Route::Faq,
        Route::Contact,
        Route::Privacy,
        Route::Terms,
        Route::Diagnostics,
    ];

    /// The stack key: the same route is the same page, so the pages below
    /// keep their state. Unique per route value.
    pub fn key(&self) -> String {
        match self {
            Route::Reader(link) => format!("reader:{link:?}"),
            Route::YoursCard(id) => format!("yours-card:{id}"),
            Route::Zikr { slug, translation } => format!("zikr:{slug}:{translation:?}"),
            Route::Settings(section) => format!("settings:{}", section.slug()),
            Route::SettingsHome => "settings".to_owned(),
            Route::Appeal(token) => format!("appeal:{token:?}"),
            Route::NewsletterConfirm { email, token } => format!("newsletter:{email}:{token}"),
            Route::NotFound(path) => format!("not-found:{path}"),
            route => route.key_str().into(),
        }
    }

    /// The route's family key, as a literal: palette command ids, test ids.
    /// Routes of one family (every reader target) share it.
    pub fn key_str(&self) -> &'static str {
        match self {
            Route::Home => "home",
            Route::SurahIndex => "surah",
            Route::JuzIndex => "juz",
            Route::PagesIndex => "pages",
            Route::Reader(_) => "reader",
            Route::Search => "search",
            Route::Bookmarks => "bookmarks",
            Route::Yours => "yours",
            Route::YoursCard(_) => "yours-card",
            Route::Azkar => "azkar",
            Route::Zikr { .. } => "zikr",
            Route::DailyAyah => "daily-ayah",
            Route::Downloads => "downloads",
            Route::Settings(_) | Route::SettingsHome => "settings",
            Route::Account => "account",
            Route::Login => "login",
            Route::Register => "register",
            Route::VerifyEmail => "verify-email",
            Route::ForgotPassword => "forgot-password",
            Route::Totp => "totp",
            Route::Appeal(_) => "appeal",
            Route::Report => "report",
            Route::NewsletterConfirm { .. } => "newsletter-confirm",
            Route::About => "about",
            Route::Faq => "faq",
            Route::Contact => "contact",
            Route::Privacy => "privacy",
            Route::Terms => "terms",
            Route::Diagnostics => "diagnostics",
            Route::NotFound(_) => "not-found",
        }
    }

    /// What the sidebar, the tabs, the palette and the tests call it, in
    /// the current locale (reading it subscribes inside a binding).
    pub fn label(&self) -> String {
        self.label_str().into()
    }

    /// The label as a `&'static str` (static contexts: tabs, palette
    /// entries), in the current locale.
    pub fn label_str(&self) -> &'static str {
        crate::stores::locale::tr(self.label_key())
    }

    /// The catalogue key of the label: a web key where the web shows the
    /// same word for the same page, else the native-only namespace
    /// (`web/messages/native`).
    pub fn label_key(&self) -> Key {
        match self {
            Route::Home => keys::READER_SEO_HOME,
            Route::SurahIndex => keys::NATIVE_ROUTE_READ,
            Route::JuzIndex => keys::NAV_JUZ,
            Route::PagesIndex => keys::NAV_PAGES,
            Route::Reader(_) => keys::NATIVE_ROUTE_READER,
            Route::Search => keys::NAV_SEARCH_PAGE,
            Route::Bookmarks => keys::NAV_BOOKMARKS,
            Route::Yours => keys::NAV_YOURS,
            Route::YoursCard(_) => keys::NATIVE_ROUTE_CARD,
            Route::Azkar => keys::NATIVE_ROUTE_AZKAR,
            Route::Zikr { .. } => keys::READER_CARDS_KIND_ZIKR,
            Route::DailyAyah => keys::NATIVE_ROUTE_DAILY_AYAH,
            Route::Downloads => keys::DOWNLOADS_TITLE,
            Route::Settings(_) | Route::SettingsHome => keys::NAV_SETTINGS,
            Route::Account => keys::NAV_ACCOUNT,
            Route::Login => keys::NATIVE_ROUTE_LOG_IN,
            Route::Register => keys::AUTH_CREATE_ACCOUNT,
            Route::VerifyEmail => keys::NATIVE_ROUTE_VERIFY_EMAIL,
            Route::ForgotPassword => keys::NATIVE_ROUTE_FORGOT_PASSWORD,
            Route::Totp => keys::AUTH_TOTP_HEADING,
            Route::Appeal(_) => keys::NATIVE_ROUTE_APPEAL,
            Route::Report => keys::REPORT_HEADING,
            Route::NewsletterConfirm { .. } => keys::NATIVE_ROUTE_NEWSLETTER,
            Route::About => keys::FOOTER_ABOUT,
            Route::Faq => keys::FOOTER_FAQ,
            Route::Contact => keys::FOOTER_CONTACT,
            Route::Privacy => keys::NATIVE_ROUTE_PRIVACY,
            Route::Terms => keys::NATIVE_ROUTE_TERMS,
            Route::Diagnostics => keys::NATIVE_ROUTE_DIAGNOSTICS,
            Route::NotFound(_) => keys::NATIVE_ROUTE_NOT_FOUND,
        }
    }

    /// The system header's title.
    pub fn title(&self) -> SharedString {
        self.label().into()
    }

    /// The tab bar's icon: an SF Symbol on iOS, a system drawable on
    /// Android (`nsh package` cannot add app drawables); none elsewhere.
    pub fn tab_icon(&self) -> Option<&'static str> {
        use nsh_core::platform::Os;
        let (ios, android) = match self {
            Route::Home => ("house", "android:ic_menu_compass"),
            Route::SurahIndex => ("book", "android:ic_menu_agenda"),
            Route::Search => ("magnifyingglass", "android:ic_menu_search"),
            Route::Bookmarks => ("bookmark", "android:ic_menu_save"),
            Route::Yours => ("person", "android:ic_menu_myplaces"),
            _ => return None,
        };
        match os() {
            Os::Ios => Some(ios),
            Os::Android => Some(android),
            _ => None,
        }
    }

    /// The route's Lucide icon (ISC), drawn in `currentColor`: the desktop
    /// sidebar's rows, and the themed tab bar Android shows.
    pub fn tab_svg(&self) -> &'static str {
        use crate::ui::icons::lucide;
        match self {
            Route::Home => lucide!(
                r#"<path d="M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8"/><path d="M3 10a2 2 0 0 1 .709-1.528l7-6a2 2 0 0 1 2.582 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>"#
            ),
            Route::SurahIndex | Route::Reader(_) => lucide!(
                r#"<path d="M12 7v14"/><path d="M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z"/>"#
            ),
            Route::JuzIndex => lucide!(
                r#"<path d="M12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83z"/><path d="m22 17.65-9.17 4.16a2 2 0 0 1-1.66 0L2 17.65"/><path d="m22 12.65-9.17 4.16a2 2 0 0 1-1.66 0L2 12.65"/>"#
            ),
            Route::Search => {
                lucide!(r#"<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>"#)
            }
            Route::Bookmarks => {
                lucide!(r#"<path d="m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16z"/>"#)
            }
            Route::Yours | Route::YoursCard(_) | Route::Account => lucide!(
                r#"<path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/>"#
            ),
            Route::Azkar | Route::Zikr { .. } | Route::DailyAyah => lucide!(
                r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/>"#
            ),
            Route::Downloads => lucide!(
                r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m7 10 5 5 5-5"/><path d="M12 15V3"/>"#
            ),
            Route::Settings(_) | Route::SettingsHome => lucide!(
                r#"<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>"#
            ),
            Route::Diagnostics => lucide!(r#"<path d="M22 12h-4l-3 9L9 3l-3 9H2"/>"#),
            _ => lucide!(
                r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M16 13H8M16 17H8M10 9H8"/>"#
            ),
        }
    }

    /// The SF Symbol the macOS command bar shows for the route.
    pub fn symbol(&self) -> &'static str {
        match self {
            Route::Home => "house",
            Route::SurahIndex | Route::Reader(_) => "book",
            Route::JuzIndex => "square.stack.3d.up",
            Route::PagesIndex => "doc.text",
            Route::Search => "magnifyingglass",
            Route::Bookmarks => "bookmark",
            Route::Yours | Route::YoursCard(_) | Route::Account => "person",
            Route::Azkar | Route::Zikr { .. } | Route::DailyAyah => "sun.max",
            Route::Downloads => "arrow.down.circle",
            Route::Settings(_) | Route::SettingsHome => "gearshape",
            Route::Diagnostics => "waveform.path.ecg",
            _ => "doc",
        }
    }

    /// The test id of the route's tab in the themed (Android) tab bar.
    pub fn tab_id(&self) -> &'static str {
        match self {
            Route::Home => "tab-home",
            Route::SurahIndex => "tab-surah",
            Route::Search => "tab-search",
            Route::Bookmarks => "tab-bookmarks",
            _ => "tab-yours",
        }
    }

    /// The sidebar row's test id (`nav-<key>`).
    pub fn nav_row_id(&self) -> &'static str {
        match self {
            Route::Home => "nav-home",
            Route::SurahIndex => "nav-surah",
            Route::JuzIndex => "nav-juz",
            Route::PagesIndex => "nav-pages",
            Route::Search => "nav-search",
            Route::Bookmarks => "nav-bookmarks",
            Route::Yours => "nav-yours",
            Route::Azkar => "nav-azkar",
            Route::Downloads => "nav-downloads",
            Route::Settings(_) | Route::SettingsHome => "nav-settings",
            _ => "nav-other",
        }
    }

    /// One of the phone's tabs: a root there, so it shows no back button.
    pub fn is_tab(&self) -> bool {
        Route::TABS.contains(self)
    }

    /// A page whose top is a fixed bar of controls rather than its scroll
    /// (the reader's tools, an index's segments): the phones' header stays
    /// the standard bar above it instead of a large title over the scroll.
    pub fn has_top_bar(&self) -> bool {
        matches!(
            self,
            Route::Reader(_) | Route::SurahIndex | Route::JuzIndex | Route::PagesIndex
        )
    }

    /// A page pushed over its parent rather than opened in its place; the
    /// phone's tab bar steps aside while it is up.
    pub fn is_detail(&self) -> bool {
        matches!(
            self,
            Route::Reader(_) | Route::YoursCard(_) | Route::Zikr { .. }
        )
    }

    /// The route a detail sits on.
    pub fn parent(&self) -> Option<Route> {
        match self {
            Route::Reader(_) => Some(Route::SurahIndex),
            Route::YoursCard(_) => Some(Route::Yours),
            Route::Zikr { .. } => Some(Route::Azkar),
            _ => None,
        }
    }

    /// The page's content, made by the feature areas. Each arm calls the
    /// feature's page fn; those signatures are the mounting contract.
    pub fn page(&self) -> AnyElement {
        match self.clone() {
            Route::Home => features::home::page().into_element(),
            Route::SurahIndex => features::index::surah_index_page().into_element(),
            Route::JuzIndex => features::index::juz_index_page().into_element(),
            Route::PagesIndex => features::index::pages_index_page().into_element(),
            Route::Reader(link) => features::reader::page(link).into_element(),
            Route::Search => features::search::page().into_element(),
            Route::Bookmarks => features::bookmarks::page().into_element(),
            Route::Yours => features::yours::page().into_element(),
            Route::YoursCard(id) => features::yours::card_page(id).into_element(),
            Route::Azkar => features::azkar::page().into_element(),
            Route::Zikr { slug, translation } => {
                features::azkar::zikr_page(slug, translation).into_element()
            }
            Route::DailyAyah => features::daily_ayah::page().into_element(),
            Route::Downloads => features::downloads::page().into_element(),
            Route::Settings(section) => features::settings::page(section).into_element(),
            Route::SettingsHome => features::settings::home().into_element(),
            Route::Account => features::account::page().into_element(),
            Route::Login => features::auth::login_page().into_element(),
            Route::Register => features::auth::register_page().into_element(),
            Route::VerifyEmail => features::auth::verify_email_page().into_element(),
            Route::ForgotPassword => features::auth::forgot_password_page().into_element(),
            Route::Totp => features::auth::totp_page().into_element(),
            Route::Appeal(token) => features::appeal::page(token).into_element(),
            Route::Report => features::report::page().into_element(),
            Route::NewsletterConfirm { email, token } => {
                features::newsletter::confirm_page(email, token).into_element()
            }
            Route::About => features::marketing::about_page().into_element(),
            Route::Faq => features::marketing::faq_page().into_element(),
            Route::Contact => features::marketing::contact_page().into_element(),
            Route::Privacy => features::marketing::privacy_page().into_element(),
            Route::Terms => features::marketing::terms_page().into_element(),
            Route::Diagnostics => crate::foundation::diagnostics_content().into_element(),
            Route::NotFound(path) => features::error::not_found_page(path).into_element(),
        }
    }
}

/// The route a deep-link path names: the segments after `easyquran://`,
/// in order. `None` when the path is not the app's.
///
/// The web URL grammar (reader, azkar, static pages) is parsed by
/// `eq_core::routes`; this keeps only the mapping to `Route` and the
/// native-only paths (`settings/<section>`, `diagnostics`).
pub fn route_from_deep_link(seg: &[&str]) -> Option<Route> {
    let path = format!("/{}", seg.join("/"));
    eq_core::routes::parse_path(&path)
        .map(route_from_link)
        .or_else(|| native_only_route(seg))
}

/// The route an `easyquran://` deep link or `https://easyquran.fyi` share
/// link names, query and fragment included (`?v=`, `#ayah-s-n`). An app
/// link whose path names no page is [`Route::NotFound`] (web 404); `None`
/// only for links that are not the app's.
pub fn route_from_url(url: &str) -> Option<Route> {
    if let Some(link) = eq_core::routes::parse_url(url) {
        return Some(route_from_link(link));
    }
    let path = app_path(url)?;
    if url.starts_with(eq_core::routes::SCHEME) {
        let seg: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        if let Some(route) = native_only_route(&seg) {
            return Some(route);
        }
    }
    Some(Route::NotFound(path))
}

/// The web link a route names, for share links and the deep-link round
/// trip (`eq_core::routes::link_path`). `None` for native-only pages
/// (diagnostics, a settings section other than the first).
pub fn link_for_route(route: &Route) -> Option<eq_core::routes::Link> {
    use eq_core::routes::{Link, StaticPage};
    let page = match route.clone() {
        Route::Reader(link) => return Some(Link::Reader(link)),
        Route::Zikr { slug, translation } => return Some(Link::Zikr { slug, translation }),
        Route::Home => StaticPage::Home,
        Route::SurahIndex => StaticPage::SurahIndex,
        Route::JuzIndex => StaticPage::JuzIndex,
        Route::PagesIndex => StaticPage::PagesIndex,
        Route::Azkar => StaticPage::Azkar,
        Route::Search => StaticPage::Search,
        Route::Bookmarks => StaticPage::Bookmarks,
        Route::Yours => StaticPage::Yours,
        Route::YoursCard(id) => StaticPage::YoursCard(id),
        Route::DailyAyah => StaticPage::DailyAyah,
        Route::Downloads => StaticPage::Downloads,
        Route::Settings(SettingsSection::Storage) | Route::SettingsHome => StaticPage::Settings,
        Route::Account => StaticPage::Account,
        Route::Login => StaticPage::Login,
        Route::Register => StaticPage::Register,
        Route::VerifyEmail => StaticPage::VerifyEmail,
        Route::ForgotPassword => StaticPage::ForgotPassword,
        Route::Appeal(token) => StaticPage::Appeal(token),
        Route::Report => StaticPage::Report,
        Route::NewsletterConfirm { email, token } => StaticPage::NewsletterConfirm { email, token },
        Route::About => StaticPage::About,
        Route::Faq => StaticPage::Faq,
        Route::Contact => StaticPage::Contact,
        Route::Privacy => StaticPage::Privacy,
        Route::Terms => StaticPage::Terms,
        Route::Settings(_) | Route::Totp | Route::Diagnostics | Route::NotFound(_) => {
            return None;
        }
    };
    Some(Link::Page(page))
}

/// The `Route` of a parsed web link; nothing in the link is dropped
/// (`?mode=`, `?more=`, the newsletter email and token ride along).
pub fn route_from_link(link: eq_core::routes::Link) -> Route {
    use eq_core::routes::{Link, StaticPage};
    match link {
        Link::Reader(reader) => {
            if !translation_known(reader.target.translation.as_ref()) {
                return Route::NotFound(
                    eq_core::routes::link_path(&Link::Reader(reader)).unwrap_or_default(),
                );
            }
            Route::Reader(reader)
        }
        Link::Zikr { slug, translation } => {
            let exists = eq_core::home::snippets::snippet_for_slug(&slug).is_some();
            if !exists || !translation_known(translation.as_ref()) {
                return Route::NotFound(
                    eq_core::routes::link_path(&Link::Zikr { slug, translation })
                        .unwrap_or_default(),
                );
            }
            Route::Zikr { slug, translation }
        }
        Link::Page(page) => match page {
            StaticPage::Home => Route::Home,
            StaticPage::SurahIndex => Route::SurahIndex,
            StaticPage::JuzIndex => Route::JuzIndex,
            StaticPage::PagesIndex => Route::PagesIndex,
            StaticPage::Azkar => Route::Azkar,
            StaticPage::Search => Route::Search,
            StaticPage::Bookmarks => Route::Bookmarks,
            StaticPage::Yours => Route::Yours,
            StaticPage::YoursCard(id) => Route::YoursCard(id),
            StaticPage::DailyAyah => Route::DailyAyah,
            StaticPage::Downloads => Route::Downloads,
            StaticPage::Settings => Route::Settings(SettingsSection::Storage),
            StaticPage::Account => Route::Account,
            StaticPage::Login => Route::Login,
            StaticPage::Register => Route::Register,
            StaticPage::VerifyEmail => Route::VerifyEmail,
            StaticPage::ForgotPassword => Route::ForgotPassword,
            StaticPage::Appeal(token) => Route::Appeal(token),
            StaticPage::Report => Route::Report,
            StaticPage::NewsletterConfirm { email, token } => {
                Route::NewsletterConfirm { email, token }
            }
            StaticPage::About => Route::About,
            StaticPage::Faq => Route::Faq,
            StaticPage::Contact => Route::Contact,
            StaticPage::Privacy => Route::Privacy,
            StaticPage::Terms => Route::Terms,
        },
    }
}

/// Whether a route's translation (if any) is one the catalogue has: an
/// unknown id is a 404 on the web.
fn translation_known(translation: Option<&TranslationRef>) -> bool {
    translation.is_none_or(|t| eq_core::quran::catalogue::translation(&t.id()).is_some())
}

/// The path of an app link (`easyquran://…` or an `https` link of the
/// app's hosts), query and fragment dropped. `None` for other links.
fn app_path(url: &str) -> Option<String> {
    let rest = match url.strip_prefix(eq_core::routes::SCHEME) {
        Some(rest) => rest,
        None => {
            let rest = url
                .strip_prefix("https://")
                .or_else(|| url.strip_prefix("http://"))?;
            let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
            if !eq_core::routes::HOSTS
                .iter()
                .any(|h| rest[..end].eq_ignore_ascii_case(h))
            {
                return None;
            }
            &rest[end..]
        }
    };
    let path = rest.split(['?', '#']).next().unwrap_or("");
    Some(format!("/{}", path.trim_start_matches('/')))
}

/// Paths the native app has and the web does not.
fn native_only_route(seg: &[&str]) -> Option<Route> {
    match seg {
        ["settings", slug] => SettingsSection::from_slug(slug).map(Route::Settings),
        ["diagnostics"] => Some(Route::Diagnostics),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_per_route_value() {
        let a = Route::YoursCard("a".into());
        let b = Route::YoursCard("b".into());
        assert_ne!(a.key(), b.key());
        assert_eq!(a.key_str(), b.key_str());
        let r1 = Route::Reader(ReaderLink::new(ReaderTarget::arabic(ReaderScope::Surah(1))));
        let r2 = Route::Reader(ReaderLink::new(ReaderTarget::arabic(ReaderScope::Page(1))));
        assert_ne!(r1.key(), r2.key());
    }

    #[test]
    fn links_round_trip_without_loss() {
        let reader =
            route_from_url("https://easyquran.fyi/page/3?mode=reading").expect("reader link");
        let Route::Reader(link) = &reader else {
            panic!("reader route");
        };
        assert_eq!(link.mode, Some(ReaderMode::Reading));
        let news = route_from_url("https://easyquran.fyi/newsletter/confirm#email=a%40b.c&token=x")
            .expect("newsletter link");
        assert_eq!(
            news,
            Route::NewsletterConfirm {
                email: "a@b.c".into(),
                token: "x".into()
            }
        );
        for route in [reader, news] {
            let link = link_for_route(&route).expect("web link");
            assert_eq!(route_from_link(link), route);
        }
    }

    #[test]
    fn unknown_app_links_are_not_found() {
        let nf = |url: &str| matches!(route_from_url(url), Some(Route::NotFound(_)));
        assert!(nf("easyquran://no-such-page"));
        assert!(nf("https://easyquran.fyi/115"));
        assert!(nf("https://easyquran.fyi/al-fatihah/t/xx/nobody"));
        assert!(nf("https://easyquran.fyi/azkar/no-such-zikr"));
        assert_eq!(
            route_from_url("easyquran://no-such-page"),
            Some(Route::NotFound("/no-such-page".into()))
        );
        assert_eq!(route_from_url("https://example.com/1"), None);
        assert_eq!(
            route_from_url("easyquran://diagnostics"),
            Some(Route::Diagnostics)
        );
    }

    #[test]
    fn destination_family_keys_are_distinct() {
        let mut keys: Vec<&str> = Route::DESTINATIONS.iter().map(Route::key_str).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), Route::DESTINATIONS.len());
    }
}
