pub const NAMES: [&str; 16] = [
    "EQ_API_BASE",
    "EQ_OAUTH_RELAY_BASE",
    "EQ_GA_MEASUREMENT_ID",
    "EQ_GA_API_SECRET",
    "EQ_FIREBASE_PROJECT_ID",
    "EQ_FIREBASE_SENDER_ID",
    "EQ_FIREBASE_IOS_APP_ID",
    "EQ_FIREBASE_IOS_API_KEY",
    "EQ_APPLE_SERVICES_ID",
    "EQ_FACEBOOK_APP_ID",
    "EQ_GITHUB_CLIENT_ID",
    "EQ_GOOGLE_DESKTOP_CLIENT_ID",
    "EQ_GOOGLE_DESKTOP_CLIENT_SECRET",
    "EQ_GOOGLE_IOS_CLIENT_ID",
    "EQ_GOOGLE_ANDROID_CLIENT_ID",
    "EQ_DISCORD_CLIENT_ID",
];

fn raw(name: &str) -> Option<&'static str> {
    match name {
        "EQ_API_BASE" => option_env!("EQ_API_BASE"),
        "EQ_OAUTH_RELAY_BASE" => option_env!("EQ_OAUTH_RELAY_BASE"),
        "EQ_GA_MEASUREMENT_ID" => option_env!("EQ_GA_MEASUREMENT_ID"),
        "EQ_GA_API_SECRET" => option_env!("EQ_GA_API_SECRET"),
        "EQ_FIREBASE_PROJECT_ID" => option_env!("EQ_FIREBASE_PROJECT_ID"),
        "EQ_FIREBASE_SENDER_ID" => option_env!("EQ_FIREBASE_SENDER_ID"),
        "EQ_FIREBASE_IOS_APP_ID" => option_env!("EQ_FIREBASE_IOS_APP_ID"),
        "EQ_FIREBASE_IOS_API_KEY" => option_env!("EQ_FIREBASE_IOS_API_KEY"),
        "EQ_APPLE_SERVICES_ID" => option_env!("EQ_APPLE_SERVICES_ID"),
        "EQ_FACEBOOK_APP_ID" => option_env!("EQ_FACEBOOK_APP_ID"),
        "EQ_GITHUB_CLIENT_ID" => option_env!("EQ_GITHUB_CLIENT_ID"),
        "EQ_GOOGLE_DESKTOP_CLIENT_ID" => option_env!("EQ_GOOGLE_DESKTOP_CLIENT_ID"),
        "EQ_GOOGLE_DESKTOP_CLIENT_SECRET" => option_env!("EQ_GOOGLE_DESKTOP_CLIENT_SECRET"),
        "EQ_GOOGLE_IOS_CLIENT_ID" => option_env!("EQ_GOOGLE_IOS_CLIENT_ID"),
        "EQ_GOOGLE_ANDROID_CLIENT_ID" => option_env!("EQ_GOOGLE_ANDROID_CLIENT_ID"),
        "EQ_DISCORD_CLIENT_ID" => option_env!("EQ_DISCORD_CLIENT_ID"),
        _ => None,
    }
}

pub fn get(name: &str) -> Option<&'static str> {
    raw(name).map(str::trim).filter(|value| !value.is_empty())
}
