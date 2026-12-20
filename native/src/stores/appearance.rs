use nsh_core::element::set_tokens;
use nsh_core::platform::Appearance;
use nsh_core::prelude::*;
use nsh_core::storage::Storage;

use crate::ui::tokens::{self, Palette, Seeds};

pub const STORAGE_KEY: &str = "easyquran.prefs";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AppearanceMode {
    Light,
    Dark,
    #[default]
    System,
}

impl AppearanceMode {
    pub const ALL: [AppearanceMode; 3] = [
        AppearanceMode::Light,
        AppearanceMode::Dark,
        AppearanceMode::System,
    ];

    pub fn id(self) -> &'static str {
        match self {
            AppearanceMode::Light => "light",
            AppearanceMode::Dark => "dark",
            AppearanceMode::System => "system",
        }
    }

    pub fn from_id(id: &str) -> Option<AppearanceMode> {
        AppearanceMode::ALL.into_iter().find(|m| m.id() == id)
    }

    fn engine(self) -> Appearance {
        match self {
            AppearanceMode::Light => Appearance::Light,
            AppearanceMode::Dark => Appearance::Dark,
            AppearanceMode::System => Appearance::System,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeedKey {
    Bg,
    Accent,
    Pop,
}

impl SeedKey {
    pub const ALL: [SeedKey; 3] = [SeedKey::Bg, SeedKey::Accent, SeedKey::Pop];

    pub fn id(self) -> &'static str {
        match self {
            SeedKey::Bg => "bg",
            SeedKey::Accent => "accent",
            SeedKey::Pop => "pop",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    pub mode: AppearanceMode,
    pub palette: Palette,
    pub custom: Seeds,
    pub legacy_accent: String,
    pub instant_resume: bool,
    pub system_gray_dark: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            mode: AppearanceMode::System,
            palette: Palette::Sacred,
            custom: Seeds::default(),
            legacy_accent: "emerald".to_owned(),
            instant_resume: false,
            system_gray_dark: false,
        }
    }
}

const LEGACY_ACCENTS: [&str; 4] = ["emerald", "gold", "azure", "plum"];

impl Prefs {
    pub fn from_json(json: &str) -> Prefs {
        let base = Prefs::default();
        let Ok(stored) = serde_json::from_str::<serde_json::Value>(json) else {
            return base;
        };
        if !stored.is_object() {
            return base;
        }
        let text = |key: &str| stored[key].as_str();
        let mode = text("mode")
            .and_then(AppearanceMode::from_id)
            .or_else(|| {
                text("theme")
                    .filter(|t| *t == "light" || *t == "dark")
                    .and_then(AppearanceMode::from_id)
            })
            .unwrap_or(base.mode);
        let palette = text("palette")
            .and_then(Palette::from_id)
            .or_else(|| text("surface").and_then(Palette::from_legacy_surface))
            .unwrap_or(base.palette);
        let legacy_accent = text("accent")
            .filter(|a| LEGACY_ACCENTS.contains(a))
            .map_or(base.legacy_accent, str::to_owned);
        let seed = |key: &str| {
            stored["custom"][key]
                .as_str()
                .filter(|v| tokens::derive::is_seed(v))
                .map(str::to_owned)
        };
        Prefs {
            mode,
            palette,
            custom: Seeds {
                bg: seed("bg"),
                accent: seed("accent"),
                pop: seed("pop"),
            },
            legacy_accent,
            instant_resume: stored["instantResume"] == serde_json::Value::Bool(true),
            system_gray_dark: text("darkGround") == Some("system"),
        }
    }

    pub fn to_json(&self, resolved_dark: bool) -> String {
        let mut custom = serde_json::Map::new();
        for key in SeedKey::ALL {
            if let Some(value) = self.seed(key) {
                custom.insert(key.id().to_owned(), value.into());
            }
        }
        serde_json::json!({
            "theme": if resolved_dark { "dark" } else { "light" },
            "surface": self.palette.legacy_surface(),
            "accent": self.legacy_accent,
            "palette": self.palette.id(),
            "mode": self.mode.id(),
            "custom": custom,
            "instantResume": self.instant_resume,
            "darkGround": if self.system_gray_dark { "system" } else { "black" },
        })
        .to_string()
    }

    pub fn seed(&self, key: SeedKey) -> Option<&str> {
        match key {
            SeedKey::Bg => self.custom.bg.as_deref(),
            SeedKey::Accent => self.custom.accent.as_deref(),
            SeedKey::Pop => self.custom.pop.as_deref(),
        }
    }

    fn seed_mut(&mut self, key: SeedKey) -> &mut Option<String> {
        match key {
            SeedKey::Bg => &mut self.custom.bg,
            SeedKey::Accent => &mut self.custom.accent,
            SeedKey::Pop => &mut self.custom.pop,
        }
    }
}

#[derive(Clone, Copy)]
pub struct AppearanceStore {
    prefs: Signal<Prefs>,
}

impl AppearanceStore {
    pub fn get() -> AppearanceStore {
        AppearanceStore {
            prefs: global::<Prefs>(),
        }
    }

    pub fn install() -> AppearanceStore {
        let store = AppearanceStore::get();
        if let Some(saved) = Storage::get_item(STORAGE_KEY) {
            store.prefs.set(Prefs::from_json(&saved));
        }
        let look = computed(move || {
            store
                .prefs
                .with(|p| (p.palette, p.custom.clone(), p.system_gray_dark))
        });
        effect(move || {
            let (palette, seeds, system_gray_dark) = look.get();
            match tokens::tokens_for(palette, &seeds, system_gray_dark) {
                Ok(tokens) => set_tokens(tokens),
                Err(error) => log::warn!("appearance: theme not applied: {error}"),
            }
        });
        let mode = computed(move || store.prefs.with(|p| p.mode));
        effect(move || set_color_scheme(mode.get().engine()));
        store
    }

    pub fn prefs(&self) -> Prefs {
        self.prefs.get()
    }

    pub fn mode(&self) -> AppearanceMode {
        self.prefs.with(|p| p.mode)
    }

    pub fn palette(&self) -> Palette {
        self.prefs.with(|p| p.palette)
    }

    pub fn custom(&self) -> Seeds {
        self.prefs.with(|p| p.custom.clone())
    }

    pub fn has_custom(&self) -> bool {
        self.prefs.with(|p| p.custom.any())
    }

    pub fn is_dark(&self) -> bool {
        dark()
    }

    pub fn system_gray_dark(&self) -> bool {
        self.prefs.with(|p| p.system_gray_dark)
    }

    pub fn set_system_gray_dark(&self, on: bool) {
        self.write(|p| p.system_gray_dark = on);
    }

    pub fn instant_resume(&self) -> bool {
        self.prefs.with(|p| p.instant_resume)
    }

    pub fn css(&self) -> String {
        let prefs = self.prefs.get_untracked();
        let scheme = if dark() { "dark" } else { "light" };
        let selector = format!(
            "[data-palette=\"{}\"][data-mode=\"{scheme}\"]",
            prefs.palette.id()
        );
        tokens::derive::tokens_to_css(&tokens::derive::derive_tokens(&prefs.custom), &selector)
    }

    pub fn set_mode(&self, mode: AppearanceMode) {
        self.write(|p| p.mode = mode);
    }

    pub fn toggle_mode(&self) {
        let next = if dark() {
            AppearanceMode::Light
        } else {
            AppearanceMode::Dark
        };
        self.set_mode(next);
    }

    pub fn set_palette(&self, palette: Palette) {
        self.write(|p| p.palette = palette);
    }

    pub fn set_legacy_accent(&self, accent: &str) {
        if !LEGACY_ACCENTS.contains(&accent) {
            return;
        }
        self.write(|p| {
            p.legacy_accent = accent.to_owned();
            p.custom.accent = None;
        });
    }

    pub fn set_custom(&self, key: SeedKey, hex: Option<&str>) {
        let value = hex
            .filter(|v| tokens::derive::is_seed(v))
            .map(str::to_owned);
        self.write(|p| *p.seed_mut(key) = value);
    }

    pub fn clear_custom(&self) {
        self.write(|p| p.custom = Seeds::default());
    }

    pub fn set_instant_resume(&self, value: bool) {
        self.write(|p| p.instant_resume = value);
    }

    pub fn reset(&self) {
        self.write(|p| *p = Prefs::default());
    }

    fn write(&self, change: impl FnOnce(&mut Prefs)) {
        let mut next = self.prefs.get_untracked();
        change(&mut next);
        let resolved_dark = match next.mode {
            AppearanceMode::Light => false,
            AppearanceMode::Dark => true,
            AppearanceMode::System => dark(),
        };
        if let Err(error) = Storage::set_item(STORAGE_KEY, next.to_json(resolved_dark)) {
            log::warn!("appearance: not saved: {error:?}");
        }
        self.prefs.set(next);
    }
}
