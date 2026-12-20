use nsh_base::theme;
use nsh_core::prelude::*;

pub const BASE_THEME: &str = include_str!("../../themes/theme.json");

const MACOS_GROUND: &str = include_str!("../../themes/macos.json");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Palette {
    #[default]
    Sacred,
    Ink,
    Sepia,
    Sapphire,
}

impl Palette {
    pub const ALL: [Palette; 4] = [
        Palette::Sacred,
        Palette::Ink,
        Palette::Sepia,
        Palette::Sapphire,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Palette::Sacred => "sacred",
            Palette::Ink => "ink",
            Palette::Sepia => "sepia",
            Palette::Sapphire => "sapphire",
        }
    }

    pub fn from_id(id: &str) -> Option<Palette> {
        Palette::ALL.into_iter().find(|p| p.id() == id)
    }

    pub fn legacy_surface(self) -> &'static str {
        match self {
            Palette::Sacred => "mocha",
            Palette::Ink => "ink",
            Palette::Sepia => "paper",
            Palette::Sapphire => "slate",
        }
    }

    pub fn from_legacy_surface(surface: &str) -> Option<Palette> {
        match surface {
            "ink" | "contrast" => Some(Palette::Ink),
            "paper" => Some(Palette::Sepia),
            "slate" => Some(Palette::Sapphire),
            "mocha" => Some(Palette::Sacred),
            _ => None,
        }
    }

    fn file(self) -> &'static str {
        match self {
            Palette::Sacred => include_str!("../../themes/palettes/sacred.json"),
            Palette::Ink => include_str!("../../themes/palettes/ink.json"),
            Palette::Sepia => include_str!("../../themes/palettes/sepia.json"),
            Palette::Sapphire => include_str!("../../themes/palettes/sapphire.json"),
        }
    }

    pub fn swatch(self) -> AdaptiveColor {
        let file: serde_json::Value = serde_json::from_str(self.file()).unwrap_or_default();
        let read = |mode: &str| {
            file["swatch"][mode]
                .as_str()
                .and_then(derive::parse_hex)
                .map(derive::Rgb::to_hsla)
                .unwrap_or_else(|| theme().primary.light)
        };
        AdaptiveColor::new(read("light"), read("dark"))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Seeds {
    pub bg: Option<String>,
    pub accent: Option<String>,
    pub pop: Option<String>,
}

impl Seeds {
    pub fn any(&self) -> bool {
        self.bg.is_some() || self.accent.is_some() || self.pop.is_some()
    }
}

pub fn theme_json(palette: Palette, seeds: &Seeds, system_gray_dark: bool) -> String {
    let mut base: serde_json::Value = serde_json::from_str(BASE_THEME).unwrap_or_default();
    let overrides: serde_json::Value = serde_json::from_str(palette.file()).unwrap_or_default();
    let ground: serde_json::Value = if crate::ui::native_kit::on_macos() {
        serde_json::from_str(MACOS_GROUND).unwrap_or_default()
    } else {
        serde_json::Value::Null
    };
    if crate::ui::native_kit::on_macos() || os() == nsh_core::platform::Os::Ios {
        base["cssVars"]["theme"]["font-sans"] =
            serde_json::Value::String("system-ui, sans-serif".to_owned());
    }
    let derived = derive::derive_tokens(seeds);
    for mode in ["light", "dark"] {
        let Some(vars) = base["cssVars"][mode].as_object_mut() else {
            continue;
        };
        let ground_mode = mode == "light" || system_gray_dark;
        for layer in [&overrides, &ground] {
            if std::ptr::eq(layer, &ground) && !ground_mode {
                continue;
            }
            if let Some(layer_vars) = layer[mode].as_object() {
                for (name, value) in layer_vars {
                    vars.insert(name.clone(), value.clone());
                }
            }
        }
        for (name, value) in &derived {
            vars.insert((*name).to_owned(), serde_json::Value::String(value.clone()));
        }
    }
    base.to_string()
}

pub fn tokens_for(
    palette: Palette,
    seeds: &Seeds,
    system_gray_dark: bool,
) -> Result<nsh_core::element::Tokens, String> {
    nsh_base::tokens_of(Some(&theme_json(palette, seeds, system_gray_dark)))
}

pub fn resolved(color: AdaptiveColor) -> Hsla {
    if dark() { color.dark } else { color.light }
}

fn token(name: &'static str, fallback: AdaptiveColor) -> AdaptiveColor {
    theme().color(name).unwrap_or(fallback)
}

fn length(name: &'static str, fallback: f32) -> Length {
    px(theme().number(name).unwrap_or(fallback)).into()
}

pub fn background_subtle() -> AdaptiveColor {
    token("background-subtle", theme().background)
}

pub fn surface() -> AdaptiveColor {
    token("surface", theme().card)
}

pub fn surface_raised() -> AdaptiveColor {
    token("surface-raised", theme().popover)
}

pub fn surface_hover() -> AdaptiveColor {
    token("surface-hover", theme().muted)
}

pub fn hover_tint() -> AdaptiveColor {
    theme().foreground.opacity(0.07)
}

pub fn press_tint() -> AdaptiveColor {
    theme().foreground.opacity(0.12)
}

pub fn tint_rest() -> AdaptiveColor {
    theme().foreground.opacity(0.0)
}

pub fn primary_tint() -> AdaptiveColor {
    theme().primary.opacity(0.12)
}

pub fn foreground_secondary() -> AdaptiveColor {
    token("foreground-secondary", theme().foreground)
}

pub fn muted_text() -> AdaptiveColor {
    token("muted-text", theme().muted_foreground)
}

pub fn border_strong() -> AdaptiveColor {
    token("border-strong", theme().input)
}

pub fn primary_hover() -> AdaptiveColor {
    token("primary-hover", theme().primary)
}

pub fn primary_soft() -> AdaptiveColor {
    token("primary-soft", theme().muted)
}

pub fn focus_ring() -> AdaptiveColor {
    token("focus-ring", theme().ring)
}

pub fn gold() -> AdaptiveColor {
    token("gold", theme().primary)
}

pub fn gold_strong() -> AdaptiveColor {
    token("gold-strong", theme().primary)
}

pub fn gold_soft() -> AdaptiveColor {
    token("gold-soft", theme().muted)
}

pub fn destructive_foreground() -> AdaptiveColor {
    token("destructive-foreground", theme().background)
}

pub fn success() -> AdaptiveColor {
    token("success", theme().foreground)
}

pub fn success_foreground() -> AdaptiveColor {
    token("success-foreground", theme().background)
}

pub fn warning() -> AdaptiveColor {
    token("warning", theme().foreground)
}

pub fn warning_foreground() -> AdaptiveColor {
    token("warning-foreground", theme().background)
}

pub fn danger() -> AdaptiveColor {
    token("danger", theme().destructive)
}

pub fn info() -> AdaptiveColor {
    token("info", theme().foreground)
}

pub fn info_foreground() -> AdaptiveColor {
    token("info-foreground", theme().background)
}

pub fn up() -> AdaptiveColor {
    token("up", theme().foreground)
}

pub fn down() -> AdaptiveColor {
    token("down", theme().foreground)
}

pub fn backdrop() -> AdaptiveColor {
    token("backdrop", theme().foreground)
}

pub fn tooltip() -> AdaptiveColor {
    token("tooltip", theme().foreground)
}

pub fn tooltip_foreground() -> AdaptiveColor {
    token("tooltip-foreground", theme().background)
}

pub fn reader_background() -> AdaptiveColor {
    token("reader-background", theme().background)
}

pub fn quran_foreground() -> AdaptiveColor {
    token("quran-foreground", theme().foreground)
}

pub fn translation_foreground() -> AdaptiveColor {
    token("translation-foreground", theme().foreground)
}

pub fn reader_divider() -> AdaptiveColor {
    token("reader-divider", theme().border)
}

pub fn hue(slot: u8) -> AdaptiveColor {
    token(HUES[hue_index(slot)], theme().primary)
}

pub fn hue_soft(slot: u8) -> AdaptiveColor {
    token(HUE_SOFTS[hue_index(slot)], theme().muted)
}

pub fn on_hue(slot: u8) -> AdaptiveColor {
    token(ON_HUES[hue_index(slot)], theme().primary_foreground)
}

pub fn hue_legible(slot: u8) -> AdaptiveColor {
    token(HUE_LEGIBLES[hue_index(slot)], theme().foreground)
}

fn hue_index(slot: u8) -> usize {
    usize::from(slot.saturating_sub(1) % 8)
}

const HUES: [&str; 8] = [
    "hue-1", "hue-2", "hue-3", "hue-4", "hue-5", "hue-6", "hue-7", "hue-8",
];
const HUE_SOFTS: [&str; 8] = [
    "hue-1-soft",
    "hue-2-soft",
    "hue-3-soft",
    "hue-4-soft",
    "hue-5-soft",
    "hue-6-soft",
    "hue-7-soft",
    "hue-8-soft",
];
const ON_HUES: [&str; 8] = [
    "on-hue-1", "on-hue-2", "on-hue-3", "on-hue-4", "on-hue-5", "on-hue-6", "on-hue-7", "on-hue-8",
];
const HUE_LEGIBLES: [&str; 8] = [
    "hue-1-legible",
    "hue-2-legible",
    "hue-3-legible",
    "hue-4-legible",
    "hue-5-legible",
    "hue-6-legible",
    "hue-7-legible",
    "hue-8-legible",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TajweedClass {
    HamzatWasl,
    Silent,
    LamShamsiyyah,
    MaddaNormal,
    MaddaPermissible,
    MaddaNecessary,
    MaddaObligatory,
    Qalqalah,
    IkhfaShafawi,
    Ikhfa,
    IdghamShafawi,
    Iqlab,
    IdghamGhunnah,
    IdghamNoGhunnah,
    IdghamMutajanisayn,
    IdghamMutaqaribayn,
    Ghunnah,
}

impl TajweedClass {
    pub fn from_letter(letter: char) -> Option<TajweedClass> {
        Some(match letter {
            'h' => TajweedClass::HamzatWasl,
            's' => TajweedClass::Silent,
            'l' => TajweedClass::LamShamsiyyah,
            'n' => TajweedClass::MaddaNormal,
            'p' => TajweedClass::MaddaPermissible,
            'm' => TajweedClass::MaddaNecessary,
            'o' => TajweedClass::MaddaObligatory,
            'q' => TajweedClass::Qalqalah,
            'c' => TajweedClass::IkhfaShafawi,
            'f' => TajweedClass::Ikhfa,
            'w' => TajweedClass::IdghamShafawi,
            'i' => TajweedClass::Iqlab,
            'a' => TajweedClass::IdghamGhunnah,
            'u' => TajweedClass::IdghamNoGhunnah,
            'd' => TajweedClass::IdghamMutajanisayn,
            'b' => TajweedClass::IdghamMutaqaribayn,
            'g' => TajweedClass::Ghunnah,
            _ => return None,
        })
    }

    pub fn letter(self) -> char {
        match self {
            TajweedClass::HamzatWasl => 'h',
            TajweedClass::Silent => 's',
            TajweedClass::LamShamsiyyah => 'l',
            TajweedClass::MaddaNormal => 'n',
            TajweedClass::MaddaPermissible => 'p',
            TajweedClass::MaddaNecessary => 'm',
            TajweedClass::MaddaObligatory => 'o',
            TajweedClass::Qalqalah => 'q',
            TajweedClass::IkhfaShafawi => 'c',
            TajweedClass::Ikhfa => 'f',
            TajweedClass::IdghamShafawi => 'w',
            TajweedClass::Iqlab => 'i',
            TajweedClass::IdghamGhunnah => 'a',
            TajweedClass::IdghamNoGhunnah => 'u',
            TajweedClass::IdghamMutajanisayn => 'd',
            TajweedClass::IdghamMutaqaribayn => 'b',
            TajweedClass::Ghunnah => 'g',
        }
    }

    fn token(self) -> &'static str {
        match self {
            TajweedClass::HamzatWasl => "tajweed-h",
            TajweedClass::Silent => "tajweed-s",
            TajweedClass::LamShamsiyyah => "tajweed-l",
            TajweedClass::MaddaNormal => "tajweed-n",
            TajweedClass::MaddaPermissible => "tajweed-p",
            TajweedClass::MaddaNecessary => "tajweed-m",
            TajweedClass::MaddaObligatory => "tajweed-o",
            TajweedClass::Qalqalah => "tajweed-q",
            TajweedClass::IkhfaShafawi => "tajweed-c",
            TajweedClass::Ikhfa => "tajweed-f",
            TajweedClass::IdghamShafawi => "tajweed-w",
            TajweedClass::Iqlab => "tajweed-i",
            TajweedClass::IdghamGhunnah => "tajweed-a",
            TajweedClass::IdghamNoGhunnah => "tajweed-u",
            TajweedClass::IdghamMutajanisayn => "tajweed-d",
            TajweedClass::IdghamMutaqaribayn => "tajweed-b",
            TajweedClass::Ghunnah => "tajweed-g",
        }
    }
}

pub fn tajweed(class: TajweedClass) -> AdaptiveColor {
    token(class.token(), quran_foreground())
}

pub fn radius_sm() -> Length {
    length("radius-sm", 8.0)
}

pub fn radius_md() -> Length {
    length("radius-md", 10.0)
}

pub fn radius_xl() -> Length {
    length("radius-xl", 14.0)
}

pub fn radius_pill() -> Length {
    length("radius-pill", 999.0)
}

pub fn radius_highlight() -> Length {
    length("radius-highlight", 16.0)
}

pub mod derive {
    use nsh_core::prelude::Hsla;

    use super::Seeds;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Rgb {
        pub r: f64,
        pub g: f64,
        pub b: f64,
    }

    impl Rgb {
        pub fn to_hsla(self) -> Hsla {
            nsh_core::color::Rgba {
                r: (channel(self.r) as f32) / 255.0,
                g: (channel(self.g) as f32) / 255.0,
                b: (channel(self.b) as f32) / 255.0,
                a: 1.0,
            }
            .to_hsla()
        }
    }

    const WHITE: Rgb = Rgb {
        r: 255.0,
        g: 255.0,
        b: 255.0,
    };
    const BLACK: Rgb = Rgb {
        r: 0.0,
        g: 0.0,
        b: 0.0,
    };

    pub fn parse_hex(hex: &str) -> Option<Rgb> {
        let digits = hex.trim();
        let digits = digits.strip_prefix('#').unwrap_or(digits);
        if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let full: String = match digits.len() {
            3 => digits.chars().flat_map(|c| [c, c]).collect(),
            6 => digits.to_owned(),
            _ => return None,
        };
        let at = |i: usize| u8::from_str_radix(&full[i..i + 2], 16).ok().map(f64::from);
        Some(Rgb {
            r: at(0)?,
            g: at(2)?,
            b: at(4)?,
        })
    }

    pub fn is_seed(value: &str) -> bool {
        value.len() == 7
            && value.starts_with('#')
            && value[1..].chars().all(|c| c.is_ascii_hexdigit())
    }

    fn channel(n: f64) -> u8 {
        n.round().clamp(0.0, 255.0) as u8
    }

    pub fn to_hex(c: Rgb) -> String {
        format!(
            "#{:02x}{:02x}{:02x}",
            channel(c.r),
            channel(c.g),
            channel(c.b)
        )
    }

    pub fn luminance(c: Rgb) -> f64 {
        let ch = |v: f64| {
            let s = v / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
    }

    pub fn is_light(c: Rgb) -> bool {
        luminance(c) > 0.45
    }

    pub fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
        Rgb {
            r: a.r + (b.r - a.r) * t,
            g: a.g + (b.g - a.g) * t,
            b: a.b + (b.b - a.b) * t,
        }
    }

    fn shift(c: Rgb, t: f64) -> Rgb {
        if t >= 0.0 {
            mix(c, WHITE, t)
        } else {
            mix(c, BLACK, -t)
        }
    }

    fn rgba(c: Rgb, a: f64) -> String {
        format!(
            "rgba({}, {}, {}, {a})",
            channel(c.r),
            channel(c.g),
            channel(c.b)
        )
    }

    fn linear_to_channel(y: f64) -> f64 {
        if y <= 0.0031308 {
            y * 12.92
        } else {
            1.055 * y.powf(1.0 / 2.4) - 0.055
        }
    }

    fn to_neutral(seed: Rgb) -> Rgb {
        let c = f64::from(channel(linear_to_channel(luminance(seed)) * 255.0));
        Rgb { r: c, g: c, b: c }
    }

    fn background_tokens(raw: Rgb, out: &mut Vec<(&'static str, String)>) {
        let seed = to_neutral(raw);
        let light = is_light(seed);
        let dir = if light { -1.0 } else { 1.0 };
        let ink = if light { BLACK } else { WHITE };
        let subtle = shift(seed, dir * 0.03);
        let surface = shift(seed, if light { 0.05 } else { 0.055 });
        let raised = shift(seed, if light { 0.1 } else { 0.09 });
        let hover = shift(seed, dir * if light { 0.055 } else { 0.1 });
        out.extend([
            ("background", to_hex(seed)),
            ("background-subtle", to_hex(subtle)),
            ("surface", to_hex(surface)),
            ("surface-raised", to_hex(raised)),
            ("surface-hover", to_hex(hover)),
            (
                "foreground",
                to_hex(mix(seed, ink, if light { 0.92 } else { 0.97 })),
            ),
            (
                "foreground-secondary",
                to_hex(mix(seed, ink, if light { 0.76 } else { 0.8 })),
            ),
            (
                "muted-text",
                to_hex(mix(seed, ink, if light { 0.6 } else { 0.64 })),
            ),
            ("border", rgba(ink, if light { 0.12 } else { 0.09 })),
            ("border-strong", rgba(ink, if light { 0.18 } else { 0.14 })),
            (
                "reader-background",
                to_hex(if light { raised } else { shift(seed, -0.2) }),
            ),
        ]);
    }

    fn accent_tokens(seed: Rgb, out: &mut Vec<(&'static str, String)>) {
        let on_light = is_light(seed);
        let on = if on_light {
            to_hex(mix(seed, BLACK, 0.88))
        } else {
            "#ffffff".to_owned()
        };
        out.extend([
            ("primary", to_hex(seed)),
            (
                "primary-hover",
                to_hex(shift(seed, if on_light { -0.08 } else { 0.08 })),
            ),
            ("primary-foreground", on.clone()),
            (
                "primary-soft",
                rgba(seed, if on_light { 0.12 } else { 0.16 }),
            ),
            ("focus-ring", to_hex(seed)),
            ("on-hue-1", on),
            ("gold", to_hex(seed)),
            ("gold-soft", rgba(seed, 0.13)),
        ]);
    }

    fn pop_tokens(seed: Rgb, out: &mut Vec<(&'static str, String)>) {
        out.extend([
            ("gold", to_hex(seed)),
            ("gold-strong", to_hex(seed)),
            ("gold-soft", rgba(seed, 0.13)),
        ]);
    }

    pub fn derive_tokens(seeds: &Seeds) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        if let Some(bg) = seeds.bg.as_deref().and_then(parse_hex) {
            background_tokens(bg, &mut out);
        }
        if let Some(accent) = seeds.accent.as_deref().and_then(parse_hex) {
            accent_tokens(accent, &mut out);
        }
        if let Some(pop) = seeds.pop.as_deref().and_then(parse_hex) {
            pop_tokens(pop, &mut out);
        }
        out
    }

    pub fn tokens_to_css(tokens: &[(&'static str, String)], selector: &str) -> String {
        let body: Vec<String> = tokens
            .iter()
            .map(|(name, value)| format!("  --{}: {value};", web_name(name)))
            .collect();
        format!("{selector} {{\n{}\n}}", body.join("\n"))
    }

    fn web_name(name: &str) -> &str {
        match name {
            "muted-text" => "muted",
            "gold" => "accent",
            "gold-strong" => "accent-strong",
            "gold-soft" => "accent-soft",
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_custom_token_is_declared() {
        let theme: serde_json::Value = serde_json::from_str(BASE_THEME).unwrap();
        for mode in ["light", "dark"] {
            let vars = theme["cssVars"][mode].as_object().unwrap();
            let mut names = vec![
                "background-subtle",
                "surface",
                "surface-raised",
                "surface-hover",
                "foreground-secondary",
                "muted-text",
                "border-strong",
                "primary-hover",
                "primary-soft",
                "focus-ring",
                "gold",
                "gold-strong",
                "gold-soft",
                "destructive-foreground",
                "success",
                "success-foreground",
                "warning",
                "warning-foreground",
                "danger",
                "info",
                "info-foreground",
                "up",
                "down",
                "backdrop",
                "tooltip",
                "tooltip-foreground",
                "reader-background",
                "quran-foreground",
                "translation-foreground",
                "reader-divider",
            ];
            names.extend(HUES);
            names.extend(HUE_SOFTS);
            names.extend(ON_HUES);
            names.extend(HUE_LEGIBLES);
            for letter in "hslnpmoqcfwiaudbg".chars() {
                names.push(TajweedClass::from_letter(letter).unwrap().token());
            }
            for name in names {
                assert!(vars.contains_key(name), "`{name}` missing from {mode}");
            }
        }
    }
}
