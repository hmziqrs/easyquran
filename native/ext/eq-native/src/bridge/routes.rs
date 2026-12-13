use eq_core::{
    quran::meta::meta,
    routes::{
        self, HOSTS, Link, ReaderLink, ReaderMode, ReaderScope, ReaderTarget, SCHEME, StaticPage,
        TranslationRef,
    },
};
use nsh_core::prelude::*;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum ScopeKind {
    #[default]
    Surah,
    Page,
    Juz,
    Hizb,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum LinkKind {
    #[default]
    Reader,
    Zikr,
    Page,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum ReaderModeKind {
    #[default]
    Verse,
    Reading,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct TranslationRoute {
    pub lang: String,
    pub translator: String,
    pub source_id: String,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ReaderRoute {
    pub kind: ScopeKind,
    pub number: u16,
    pub source_id: Option<String>,
    pub ayah: Option<u16>,
    pub mode: Option<ReaderModeKind>,
    #[prop(default)]
    pub more: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ParsedLink {
    pub kind: LinkKind,
    pub path: Option<String>,
    pub reader: Option<ReaderRoute>,
    pub slug: Option<String>,
    pub source_id: Option<String>,
    pub page: Option<String>,
    #[prop(default)]
    pub page_args: Vec<String>,
}

fn scope_of(kind: ScopeKind, number: u16) -> Option<ReaderScope> {
    match kind {
        ScopeKind::Surah => Some(ReaderScope::Surah(number)),
        ScopeKind::Page => Some(ReaderScope::Page(number)),
        ScopeKind::Juz => u8::try_from(number).ok().map(ReaderScope::Juz),
        ScopeKind::Hizb => u8::try_from(number).ok().map(ReaderScope::Hizb),
    }
}

fn scope_parts(scope: ReaderScope) -> (ScopeKind, u16) {
    match scope {
        ReaderScope::Surah(n) => (ScopeKind::Surah, n),
        ReaderScope::Page(n) => (ScopeKind::Page, n),
        ReaderScope::Juz(n) => (ScopeKind::Juz, u16::from(n)),
        ReaderScope::Hizb(n) => (ScopeKind::Hizb, u16::from(n)),
    }
}

fn mode_kind(mode: ReaderMode) -> ReaderModeKind {
    match mode {
        ReaderMode::Verse => ReaderModeKind::Verse,
        ReaderMode::Reading => ReaderModeKind::Reading,
    }
}

fn mode_of(kind: ReaderModeKind) -> ReaderMode {
    match kind {
        ReaderModeKind::Verse => ReaderMode::Verse,
        ReaderModeKind::Reading => ReaderMode::Reading,
    }
}

pub(crate) fn context(source_id: Option<&str>) -> Option<TranslationRef> {
    source_id.and_then(routes::route_context)
}

fn reader_route(link: &ReaderLink) -> ReaderRoute {
    let (kind, number) = scope_parts(link.target.scope);
    ReaderRoute {
        kind,
        number,
        source_id: link.target.translation.as_ref().map(TranslationRef::id),
        ayah: link.target.ayah,
        mode: link.mode.map(mode_kind),
        more: link.more.clone(),
    }
}

pub(crate) fn reader_link(route: &ReaderRoute) -> Option<ReaderLink> {
    let scope = scope_of(route.kind, route.number)?;
    Some(ReaderLink {
        target: ReaderTarget {
            scope,
            translation: context(route.source_id.as_deref()),
            ayah: route.ayah,
        },
        mode: route.mode.map(mode_of),
        more: route.more.clone(),
    })
}

fn static_name(page: &StaticPage) -> (&'static str, Vec<String>) {
    match page {
        StaticPage::Home => ("home", Vec::new()),
        StaticPage::SurahIndex => ("surahIndex", Vec::new()),
        StaticPage::JuzIndex => ("juzIndex", Vec::new()),
        StaticPage::PagesIndex => ("pagesIndex", Vec::new()),
        StaticPage::Azkar => ("azkar", Vec::new()),
        StaticPage::Search => ("search", Vec::new()),
        StaticPage::Bookmarks => ("bookmarks", Vec::new()),
        StaticPage::Yours => ("yours", Vec::new()),
        StaticPage::YoursCard(id) => ("yoursCard", vec![id.clone()]),
        StaticPage::DailyAyah => ("dailyAyah", Vec::new()),
        StaticPage::Downloads => ("downloads", Vec::new()),
        StaticPage::Settings => ("settings", Vec::new()),
        StaticPage::Account => ("account", Vec::new()),
        StaticPage::Login => ("login", Vec::new()),
        StaticPage::Register => ("register", Vec::new()),
        StaticPage::VerifyEmail => ("verifyEmail", Vec::new()),
        StaticPage::ForgotPassword => ("forgotPassword", Vec::new()),
        StaticPage::Appeal(token) => ("appeal", token.iter().cloned().collect()),
        StaticPage::Report => ("report", Vec::new()),
        StaticPage::NewsletterConfirm { email, token } => {
            ("newsletterConfirm", vec![email.clone(), token.clone()])
        }
        StaticPage::About => ("about", Vec::new()),
        StaticPage::Faq => ("faq", Vec::new()),
        StaticPage::Contact => ("contact", Vec::new()),
        StaticPage::Privacy => ("privacy", Vec::new()),
        StaticPage::Terms => ("terms", Vec::new()),
    }
}

fn arg(args: &[String], at: usize) -> String {
    args.get(at).cloned().unwrap_or_default()
}

fn static_page(name: &str, args: &[String]) -> Option<StaticPage> {
    let page = match name {
        "home" => StaticPage::Home,
        "surahIndex" => StaticPage::SurahIndex,
        "juzIndex" => StaticPage::JuzIndex,
        "pagesIndex" => StaticPage::PagesIndex,
        "azkar" => StaticPage::Azkar,
        "search" => StaticPage::Search,
        "bookmarks" => StaticPage::Bookmarks,
        "yours" => StaticPage::Yours,
        "yoursCard" => StaticPage::YoursCard(arg(args, 0)),
        "dailyAyah" => StaticPage::DailyAyah,
        "downloads" => StaticPage::Downloads,
        "settings" => StaticPage::Settings,
        "account" => StaticPage::Account,
        "login" => StaticPage::Login,
        "register" => StaticPage::Register,
        "verifyEmail" => StaticPage::VerifyEmail,
        "forgotPassword" => StaticPage::ForgotPassword,
        "appeal" => StaticPage::Appeal(args.first().cloned()),
        "report" => StaticPage::Report,
        "newsletterConfirm" => StaticPage::NewsletterConfirm {
            email: arg(args, 0),
            token: arg(args, 1),
        },
        "about" => StaticPage::About,
        "faq" => StaticPage::Faq,
        "contact" => StaticPage::Contact,
        "privacy" => StaticPage::Privacy,
        "terms" => StaticPage::Terms,
        _ => return None,
    };
    Some(page)
}

fn parsed(link: &Link) -> ParsedLink {
    let path = routes::link_path(link);
    match link {
        Link::Reader(r) => ParsedLink {
            kind: LinkKind::Reader,
            path,
            reader: Some(reader_route(r)),
            ..ParsedLink::default()
        },
        Link::Zikr { slug, translation } => ParsedLink {
            kind: LinkKind::Zikr,
            path,
            slug: Some(slug.clone()),
            source_id: translation.as_ref().map(TranslationRef::id),
            ..ParsedLink::default()
        },
        Link::Page(page) => {
            let (name, page_args) = static_name(page);
            ParsedLink {
                kind: LinkKind::Page,
                path,
                page: Some(name.to_owned()),
                page_args,
                ..ParsedLink::default()
            }
        }
    }
}

fn link_of(link: &ParsedLink) -> Option<Link> {
    match link.kind {
        LinkKind::Reader => link.reader.as_ref().and_then(reader_link).map(Link::Reader),
        LinkKind::Zikr => Some(Link::Zikr {
            slug: link.slug.clone()?,
            translation: context(link.source_id.as_deref()),
        }),
        LinkKind::Page => static_page(link.page.as_deref()?, &link.page_args).map(Link::Page),
    }
}

fn slug_of(surah: u16) -> Option<String> {
    meta().surah(surah).map(|s| s.slug.clone())
}

#[module]
pub struct EqRoutes;

#[module]
impl EqRoutes {
    pub const SCHEME: &'static str = SCHEME;
    pub const HOST: &'static str = HOSTS[0];

    pub fn parse_path(href: String) -> Option<ParsedLink> {
        routes::parse_path(&href).as_ref().map(parsed)
    }

    pub fn parse_url(url: String) -> Option<ParsedLink> {
        routes::parse_url(&url).as_ref().map(parsed)
    }

    pub fn format(link: ParsedLink) -> Option<String> {
        link_of(&link).as_ref().and_then(routes::link_path)
    }

    pub fn reader_path(route: ReaderRoute) -> Option<String> {
        reader_link(&route)
            .as_ref()
            .and_then(routes::reader_link_path)
    }

    pub fn retarget(link: ParsedLink, source_id: Option<String>) -> Option<ParsedLink> {
        let link = link_of(&link)?;
        routes::retarget(&link, context(source_id.as_deref()))
            .as_ref()
            .map(parsed)
    }

    pub fn route_context(source_id: String) -> Option<TranslationRoute> {
        routes::route_context(&source_id).map(|t| TranslationRoute {
            source_id: t.id(),
            lang: t.lang,
            translator: t.translator,
        })
    }

    pub fn surah_path(surah: u16, source_id: Option<String>) -> Option<String> {
        let slug = slug_of(surah)?;
        Some(routes::surah_path_for(
            context(source_id.as_deref()).as_ref(),
            &slug,
        ))
    }

    pub fn surah_ayah_path(surah: u16, ayah: u16, source_id: Option<String>) -> Option<String> {
        let slug = slug_of(surah)?;
        Some(routes::surah_ayah_path_for(
            context(source_id.as_deref()).as_ref(),
            &slug,
            surah,
            ayah,
        ))
    }

    pub fn surah_ayah_reveal_path(
        surah: u16,
        ayah: u16,
        source_id: Option<String>,
    ) -> Option<String> {
        let slug = slug_of(surah)?;
        Some(routes::surah_ayah_reveal_path_for(
            context(source_id.as_deref()).as_ref(),
            &slug,
            surah,
            ayah,
        ))
    }

    pub fn page_path(page: u16, source_id: Option<String>) -> String {
        routes::global_page_path_for(context(source_id.as_deref()).as_ref(), page)
    }

    pub fn juz_path(juz: u16, source_id: Option<String>) -> Option<String> {
        let juz = u8::try_from(juz).ok()?;
        Some(routes::juz_path_for(
            context(source_id.as_deref()).as_ref(),
            juz,
        ))
    }

    pub fn hizb_path(hizb: u16, source_id: Option<String>) -> Option<String> {
        let hizb = u8::try_from(hizb).ok()?;
        Some(routes::hizb_path_for(
            context(source_id.as_deref()).as_ref(),
            hizb,
        ))
    }

    pub fn snippet_path(slug: String, source_id: Option<String>) -> String {
        routes::snippet_path_for(context(source_id.as_deref()).as_ref(), &slug)
    }

    pub fn parse_more(value: String) -> Vec<String> {
        routes::parse_more(&value)
    }

    pub fn deep_link(path: String) -> String {
        format!("{SCHEME}{}", path.trim_start_matches('/'))
    }

    pub fn share_link(path: String) -> String {
        format!("https://{}/{}", HOSTS[0], path.trim_start_matches('/'))
    }
}
