use std::sync::Arc;

use eq_core::api::{
    Secret, SignInStep,
    types::{OAuthProvider, ProviderToken},
};
use nsh_auth::{
    Auth, AuthConfig, AuthError, BoxFuture, Http, HttpReply, MemoryStore, ProviderId, Session,
    SystemClock,
};
use nsh_core::element::{HttpRequest, create_root, fetch};
use nsh_core::prelude::spawn;
use sha2::{Digest, Sha256};

const APP_SCHEME: &str = "fyi.easyquran.app";

const RELAY_BASE: &str = match option_env!("EQ_OAUTH_RELAY_BASE") {
    Some(base) => base,
    None => "https://easyquran.fyi/api",
};

fn relay_url(provider: OAuthProvider) -> String {
    format!(
        "{}/auth/{}/v1/native/relay",
        RELAY_BASE.trim().trim_end_matches('/'),
        provider.as_str()
    )
}

const ORDER: [OAuthProvider; 5] = [
    OAuthProvider::Google,
    OAuthProvider::Apple,
    OAuthProvider::Facebook,
    OAuthProvider::Github,
    OAuthProvider::Discord,
];

pub fn providers() -> Vec<OAuthProvider> {
    let social: Vec<OAuthProvider> = ORDER.into_iter().filter(|p| setup(*p).is_some()).collect();
    if cfg!(target_os = "ios") && !social.contains(&OAuthProvider::Apple) {
        return Vec::new();
    }
    social
}

pub fn label(provider: OAuthProvider) -> &'static str {
    match provider {
        OAuthProvider::Google => "Google",
        OAuthProvider::Apple => "Apple",
        OAuthProvider::Facebook => "Facebook",
        OAuthProvider::Github => "GitHub",
        OAuthProvider::Discord => "Discord",
    }
}

pub(crate) async fn sign_in(provider: OAuthProvider) -> Result<SignInStep, ()> {
    let setup = setup(provider).ok_or(())?;
    let store = crate::app::auth_store();
    let client = store.client().ok_or(())?;
    if provider == OAuthProvider::Github {
        let code = github_code(&setup).await?;
        let result = client
            .oauth_native_exchange(
                provider,
                &Secret::from(code.code.as_str()),
                &Secret::from(code.verifier.as_str()),
                &code.redirect_uri,
            )
            .await;
        return store
            .complete_sign_in(result, eq_core::api::TransitionKind::OAuth)
            .await
            .map_err(|_| ());
    }
    let nonce = match provider.has_token_nonce() {
        true => Some(
            client
                .oauth_token_nonce(provider)
                .await
                .map_err(|_| ())?
                .provider_nonce,
        ),
        false => None,
    };
    let token = match provider {
        OAuthProvider::Apple => ProviderToken::Apple {
            identity_token: Secret::from(apple_id_token(&setup, nonce.as_deref()).await?.as_str()),
        },
        _ => provider_token(provider, run(&setup, nonce.as_deref()).await?)?,
    };
    let result = client.oauth_token(provider, &token).await;
    store
        .complete_sign_in(result, eq_core::api::TransitionKind::OAuth)
        .await
        .map_err(|_| ())
}

pub(crate) enum LinkError {
    Cancelled,
    FreshAuthRequired,
    Api(eq_core::api::ApiError),
}

pub(crate) async fn link_account(
    provider: OAuthProvider,
) -> Result<eq_core::api::types::IdentitySummary, LinkError> {
    let setup = setup(provider).ok_or(LinkError::Cancelled)?;
    let client = crate::app::auth_store()
        .client()
        .ok_or(LinkError::Cancelled)?;
    match client.reauth_status().await {
        Ok(status) if !status.ready => return Err(LinkError::FreshAuthRequired),
        Err(err) => return Err(LinkError::Api(err)),
        Ok(_) => {}
    }
    if provider == OAuthProvider::Github {
        let code = github_code(&setup)
            .await
            .map_err(|_| LinkError::Cancelled)?;
        return client
            .oauth_native_link(
                provider,
                &Secret::from(code.code.as_str()),
                &Secret::from(code.verifier.as_str()),
                &code.redirect_uri,
            )
            .await
            .map_err(LinkError::Api);
    }
    let nonce = match provider.has_token_nonce() {
        true => Some(
            client
                .oauth_token_nonce(provider)
                .await
                .map_err(LinkError::Api)?
                .provider_nonce,
        ),
        false => None,
    };
    let token = match provider {
        OAuthProvider::Apple => ProviderToken::Apple {
            identity_token: Secret::from(
                apple_id_token(&setup, nonce.as_deref())
                    .await
                    .map_err(|_| LinkError::Cancelled)?
                    .as_str(),
            ),
        },
        _ => provider_token(
            provider,
            run(&setup, nonce.as_deref())
                .await
                .map_err(|_| LinkError::Cancelled)?,
        )
        .map_err(|_| LinkError::Cancelled)?,
    };
    client
        .oauth_token_link(provider, &token)
        .await
        .map_err(LinkError::Api)
}

enum Redirect {
    #[cfg_attr(
        not(any(target_os = "macos", target_os = "linux", target_os = "windows")),
        allow(dead_code)
    )]
    Loopback,
    #[cfg_attr(not(any(target_os = "ios", target_os = "android")), allow(dead_code))]
    Scheme {
        scheme: String,
        path: &'static str,
    },
    Relay(OAuthProvider),
}

struct Setup {
    id: ProviderId,
    client_id: &'static str,
    redirect: Redirect,
    installed_secret: Option<&'static str>,
}

fn env_id(value: Option<&'static str>) -> Option<&'static str> {
    value.map(str::trim).filter(|v| !v.is_empty())
}

fn setup(provider: OAuthProvider) -> Option<Setup> {
    match provider {
        OAuthProvider::Google => google(),
        OAuthProvider::Discord => discord(),
        OAuthProvider::Apple => relayed(
            ProviderId::Apple,
            provider,
            option_env!("EQ_APPLE_SERVICES_ID"),
        ),
        OAuthProvider::Facebook => relayed(
            ProviderId::Facebook,
            provider,
            option_env!("EQ_FACEBOOK_APP_ID"),
        ),
        OAuthProvider::Github => relayed(
            ProviderId::Github,
            provider,
            option_env!("EQ_GITHUB_CLIENT_ID"),
        ),
    }
}

fn relayed(
    id: ProviderId,
    provider: OAuthProvider,
    client_id: Option<&'static str>,
) -> Option<Setup> {
    Some(Setup {
        id,
        client_id: env_id(client_id)?,
        redirect: Redirect::Relay(provider),
        installed_secret: None,
    })
}

#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
fn google() -> Option<Setup> {
    Some(Setup {
        id: ProviderId::Google,
        client_id: env_id(option_env!("EQ_GOOGLE_DESKTOP_CLIENT_ID"))?,
        redirect: Redirect::Loopback,
        installed_secret: env_id(option_env!("EQ_GOOGLE_DESKTOP_CLIENT_SECRET")),
    })
}

#[cfg(target_os = "ios")]
fn google() -> Option<Setup> {
    let client_id = env_id(option_env!("EQ_GOOGLE_IOS_CLIENT_ID"))?;
    let prefix = client_id.strip_suffix(".apps.googleusercontent.com")?;
    Some(Setup {
        id: ProviderId::Google,
        client_id,
        redirect: Redirect::Scheme {
            scheme: format!("com.googleusercontent.apps.{prefix}"),
            path: "/oauth2redirect",
        },
        installed_secret: None,
    })
}

#[cfg(target_os = "android")]
fn google() -> Option<Setup> {
    Some(Setup {
        id: ProviderId::Google,
        client_id: env_id(option_env!("EQ_GOOGLE_ANDROID_CLIENT_ID"))?,
        redirect: Redirect::Scheme {
            scheme: APP_SCHEME.to_owned(),
            path: "/oauth2redirect",
        },
        installed_secret: None,
    })
}

#[cfg(not(any(
    target_os = "macos",
    target_os = "linux",
    target_os = "windows",
    target_os = "ios",
    target_os = "android"
)))]
fn google() -> Option<Setup> {
    None
}

#[cfg(any(target_os = "ios", target_os = "android"))]
fn discord() -> Option<Setup> {
    Some(Setup {
        id: ProviderId::Discord,
        client_id: env_id(option_env!("EQ_DISCORD_CLIENT_ID"))?,
        redirect: Redirect::Scheme {
            scheme: APP_SCHEME.to_owned(),
            path: "/oauth/discord",
        },
        installed_secret: None,
    })
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn discord() -> Option<Setup> {
    None
}

async fn run(setup: &Setup, api_nonce: Option<&str>) -> Result<Session, ()> {
    let (redirect_uri, listener) = match &setup.redirect {
        Redirect::Loopback => {
            let (uri, listener) = loopback::bind()?;
            (uri, Some(listener))
        }
        Redirect::Scheme { scheme, path } => (format!("{scheme}:{path}"), None),
        Redirect::Relay(provider) => (relay_url(*provider), None),
    };
    let mut config = AuthConfig::for_provider(setup.id)
        .client_id(setup.client_id)
        .redirect_uri(redirect_uri.as_str());
    config.userinfo_url = None;
    config.jwks_url = None;
    config.revoke_url = None;
    if api_nonce.is_some() {
        config.use_nonce = false;
    }
    let http = NshHttp {
        installed_secret: setup.installed_secret,
    };
    let (_owner, auth) = create_root(|| {
        Auth::new(
            config,
            Arc::new(MemoryStore::new()),
            Arc::new(SystemClock),
            Arc::new(http),
        )
    });
    let request = auth.authorize_request(setup.id).map_err(|_| ())?;
    let url = authorize_url(setup.id, &request.url, api_nonce)?;
    let callback = match (&setup.redirect, listener) {
        (Redirect::Scheme { scheme, .. }, _) => scheme_session(url, scheme).await?,
        (Redirect::Relay(provider), _) => {
            let callback = scheme_session(url, APP_SCHEME).await?;
            let query = relay_query(&callback, *provider)?;
            format!("{redirect_uri}?{query}")
        }
        (Redirect::Loopback, Some(listener)) => {
            loopback::wait(url, listener, &redirect_uri).await?
        }
        (Redirect::Loopback, None) => return Err(()),
    };
    auth.complete(setup.id, &callback).await.map_err(|_| ())
}

fn authorize_url(id: ProviderId, url: &str, api_nonce: Option<&str>) -> Result<String, ()> {
    let mut parsed = url::Url::parse(url).map_err(|_| ())?;
    let drop: &[&str] = match id {
        ProviderId::Google => &["access_type", "prompt"],
        _ => &[],
    };
    let kept: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| !drop.contains(&k.as_ref()))
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    {
        let mut pairs = parsed.query_pairs_mut();
        pairs.clear();
        for (k, v) in &kept {
            pairs.append_pair(k, v);
        }
        if id == ProviderId::Google {
            pairs.append_pair("prompt", "select_account");
        }
        if let Some(nonce) = api_nonce {
            pairs.append_pair("nonce", nonce);
        }
    }
    Ok(parsed.to_string())
}

async fn scheme_session(url: String, scheme: &str) -> Result<String, ()> {
    use nsh_oauth2::{AuthSessionOutcome, AuthSessionRequest};
    match nsh_oauth2::open_auth_session(AuthSessionRequest::new(url, scheme)).await {
        Ok(AuthSessionOutcome::Completed(callback)) => Ok(callback),
        _ => Err(()),
    }
}

fn relay_query(callback: &str, provider: OAuthProvider) -> Result<String, ()> {
    let parsed = url::Url::parse(callback).map_err(|_| ())?;
    let path = format!("/oauth/{}", provider.as_str());
    if parsed.scheme() != APP_SCHEME || parsed.path() != path {
        return Err(());
    }
    Ok(parsed.query().unwrap_or_default().to_owned())
}

fn relay_fields(
    callback: &str,
    provider: OAuthProvider,
    state: &str,
) -> Result<std::collections::HashMap<String, String>, ()> {
    let query = relay_query(callback, provider)?;
    let fields: std::collections::HashMap<String, String> =
        url::form_urlencoded::parse(query.as_bytes())
            .into_owned()
            .collect();
    if fields.get("state").map(String::as_str) != Some(state) || fields.contains_key("error") {
        return Err(());
    }
    Ok(fields)
}

fn random_token() -> Result<String, ()> {
    use base64::Engine;
    let mut bytes = [0_u8; 32];
    getrandom::getrandom(&mut bytes).map_err(|_| ())?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
}

fn pkce_challenge(verifier: &str) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

async fn apple_id_token(setup: &Setup, api_nonce: Option<&str>) -> Result<String, ()> {
    let state = random_token()?;
    let mut url = url::Url::parse("https://appleid.apple.com/auth/authorize").map_err(|_| ())?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs
            .append_pair("client_id", setup.client_id)
            .append_pair("redirect_uri", &relay_url(OAuthProvider::Apple))
            .append_pair("response_type", "code id_token")
            .append_pair("response_mode", "form_post")
            .append_pair("scope", "name email")
            .append_pair("state", &state);
        if let Some(nonce) = api_nonce {
            pairs.append_pair("nonce", nonce);
        }
    }
    let callback = scheme_session(url.to_string(), APP_SCHEME).await?;
    let mut fields = relay_fields(&callback, OAuthProvider::Apple, &state)?;
    fields
        .remove("id_token")
        .filter(|token| !token.is_empty())
        .ok_or(())
}

struct GithubCode {
    code: String,
    verifier: String,
    redirect_uri: String,
}

async fn github_code(setup: &Setup) -> Result<GithubCode, ()> {
    let state = random_token()?;
    let verifier = random_token()?;
    let redirect_uri = relay_url(OAuthProvider::Github);
    let mut url = url::Url::parse("https://github.com/login/oauth/authorize").map_err(|_| ())?;
    url.query_pairs_mut()
        .append_pair("client_id", setup.client_id)
        .append_pair("redirect_uri", &redirect_uri)
        .append_pair("scope", "read:user user:email")
        .append_pair("state", &state)
        .append_pair("code_challenge", &pkce_challenge(&verifier))
        .append_pair("code_challenge_method", "S256");
    let callback = scheme_session(url.to_string(), APP_SCHEME).await?;
    let mut fields = relay_fields(&callback, OAuthProvider::Github, &state)?;
    let code = fields
        .remove("code")
        .filter(|code| !code.is_empty())
        .ok_or(())?;
    Ok(GithubCode {
        code,
        verifier,
        redirect_uri,
    })
}

fn provider_token(provider: OAuthProvider, session: Session) -> Result<ProviderToken, ()> {
    match provider {
        OAuthProvider::Google => Ok(ProviderToken::Google {
            id_token: Secret::from(session.id_token.ok_or(())?.as_str()),
            access_token: Some(Secret::from(session.access_token.as_str())),
        }),
        OAuthProvider::Apple => Ok(ProviderToken::Apple {
            identity_token: Secret::from(session.id_token.ok_or(())?.as_str()),
        }),
        OAuthProvider::Facebook | OAuthProvider::Github | OAuthProvider::Discord => Ok(
            ProviderToken::Access(Secret::from(session.access_token.as_str())),
        ),
    }
}

struct NshHttp {
    installed_secret: Option<&'static str>,
}

fn send(
    mut request: HttpRequest,
    bearer: Option<&str>,
) -> BoxFuture<'static, Result<HttpReply, AuthError>> {
    request = request.header("accept", "application/json");
    if let Some(token) = bearer {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let (tx, rx) = futures_channel::oneshot::channel();
    spawn(async move {
        let reply = fetch(request)
            .await
            .map(|response| HttpReply {
                status: response.status(),
                body: String::from_utf8_lossy(&response.body).into_owned(),
            })
            .map_err(AuthError::Network);
        let _ = tx.send(reply);
    });
    Box::pin(async move {
        rx.await
            .unwrap_or_else(|_| Err(AuthError::Network("request dropped".to_owned())))
    })
}

impl Http for NshHttp {
    fn post_form<'a>(
        &'a self,
        url: &'a str,
        form: &'a [(&'a str, String)],
        bearer: Option<&'a str>,
    ) -> BoxFuture<'a, Result<HttpReply, AuthError>> {
        let mut body = url::form_urlencoded::Serializer::new(String::new());
        for (key, value) in form {
            body.append_pair(key, value);
        }
        if let Some(secret) = self.installed_secret {
            body.append_pair("client_secret", secret);
        }
        let request = HttpRequest::new("POST", url)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(body.finish().into_bytes());
        send(request, bearer)
    }

    fn get_json<'a>(
        &'a self,
        url: &'a str,
        bearer: Option<&'a str>,
    ) -> BoxFuture<'a, Result<HttpReply, AuthError>> {
        send(HttpRequest::new("GET", url), bearer)
    }

    fn post_json<'a>(
        &'a self,
        url: &'a str,
        body: &'a serde_json::Value,
        bearer: Option<&'a str>,
    ) -> BoxFuture<'a, Result<HttpReply, AuthError>> {
        let request = HttpRequest::new("POST", url)
            .header("content-type", "application/json")
            .body(body.to_string().into_bytes());
        send(request, bearer)
    }

    fn delete<'a>(
        &'a self,
        url: &'a str,
        bearer: &'a str,
    ) -> BoxFuture<'a, Result<HttpReply, AuthError>> {
        send(HttpRequest::new("DELETE", url), Some(bearer))
    }
}

#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod loopback {
    use std::{
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        time::{Duration, Instant},
    };

    const WAIT: Duration = Duration::from_secs(300);

    pub fn bind() -> Result<(String, TcpListener), ()> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|_| ())?;
        let port = listener.local_addr().map_err(|_| ())?.port();
        Ok((format!("http://127.0.0.1:{port}"), listener))
    }

    pub async fn wait(url: String, listener: TcpListener, redirect: &str) -> Result<String, ()> {
        if !nsh_core::prelude::open_url(url).await {
            return Err(());
        }
        let query = nsh_core::prelude::blocking(move || wait_for_redirect(listener))
            .await
            .map_err(|_| ())?
            .ok_or(())?;
        Ok(format!("{redirect}/?{query}"))
    }

    fn answer(mut stream: TcpStream) -> Option<String> {
        stream.set_nonblocking(false).ok()?;
        stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
        let mut buf = [0_u8; 8192];
        let n = stream.read(&mut buf).ok()?;
        let head = String::from_utf8_lossy(buf.get(..n)?).into_owned();
        let target = head.lines().next()?.split(' ').nth(1)?.to_owned();
        let query = target.split_once('?').map(|(_, q)| q.to_owned());
        let relevant = query
            .as_deref()
            .is_some_and(|q| q.contains("code=") || q.contains("error="));
        let body = "<!doctype html><meta charset=utf-8><title>EasyQuran</title>\
                    <p>You can close this tab and return to EasyQuran.</p>";
        let status = if relevant { "200 OK" } else { "404 Not Found" };
        let _ = write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        if relevant { query } else { None }
    }

    fn wait_for_redirect(listener: TcpListener) -> Option<String> {
        listener.set_nonblocking(true).ok()?;
        let start = Instant::now();
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    if let Some(query) = answer(stream) {
                        return Some(query);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if start.elapsed() > WAIT {
                        return None;
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
                Err(_) => return None,
            }
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
mod loopback {
    pub fn bind() -> Result<(String, std::net::TcpListener), ()> {
        Err(())
    }

    pub async fn wait(
        _url: String,
        _listener: std::net::TcpListener,
        _redirect: &str,
    ) -> Result<String, ()> {
        Err(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_links_must_be_the_app_target_with_matching_state() {
        let ok = "fyi.easyquran.app:/oauth/github?code=c&state=s1";
        let fields = relay_fields(ok, OAuthProvider::Github, "s1").unwrap();
        assert_eq!(fields.get("code").map(String::as_str), Some("c"));
        for bad in [
            "fyi.easyquran.app:/oauth/github?code=c&state=s2",
            "fyi.easyquran.app:/oauth/github?code=c",
            "fyi.easyquran.app:/oauth/apple?code=c&state=s1",
            "evil:/oauth/github?code=c&state=s1",
            "https://easyquran.fyi/oauth/github?code=c&state=s1",
            "fyi.easyquran.app:/oauth/github?error=access_denied&state=s1",
        ] {
            assert!(
                relay_fields(bad, OAuthProvider::Github, "s1").is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn pkce_challenge_matches_rfc_7636_vector() {
        assert_eq!(
            pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert_eq!(random_token().unwrap().len(), 43);
    }

    #[test]
    fn google_url_carries_the_api_nonce_and_no_forced_consent() {
        let url = "https://accounts.google.com/o/oauth2/v2/auth?client_id=a&state=s\
                   &access_type=offline&prompt=consent";
        let out = authorize_url(ProviderId::Google, url, Some("n1")).unwrap();
        let parsed = url::Url::parse(&out).unwrap();
        let pairs: Vec<(String, String)> = parsed.query_pairs().into_owned().collect();
        assert!(pairs.contains(&("nonce".into(), "n1".into())));
        assert!(pairs.contains(&("prompt".into(), "select_account".into())));
        assert!(pairs.contains(&("state".into(), "s".into())));
        assert!(!pairs.iter().any(|(k, _)| k == "access_type"));
        assert_eq!(pairs.iter().filter(|(k, _)| k == "nonce").count(), 1);
    }
}
