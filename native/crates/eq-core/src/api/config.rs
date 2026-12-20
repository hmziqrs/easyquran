pub const PRODUCTION_BASE: &str = "https://easyquran.fyi/api";
pub const LOCAL_BASE: &str = "http://localhost:8888";
pub const ANDROID_EMULATOR_BASE: &str = "http://10.0.2.2:8888";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiConfig {
    base: String,
}

impl ApiConfig {
    pub fn new(base: impl Into<String>) -> Self {
        let base = base.into();
        Self {
            base: base.trim_end_matches('/').to_owned(),
        }
    }

    pub fn production() -> Self {
        Self::new(PRODUCTION_BASE)
    }

    pub fn local() -> Self {
        Self::new(LOCAL_BASE)
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{}", self.base, path)
    }
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self::production()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_base_ends_in_api() {
        assert!(ApiConfig::production().base().ends_with("/api"));
        assert_eq!(
            ApiConfig::new("http://localhost:8888/").url("/csrf/v1/generate"),
            "http://localhost:8888/csrf/v1/generate"
        );
    }
}
