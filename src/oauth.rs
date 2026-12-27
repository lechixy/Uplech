//! Google OAuth 2.0 for installed (desktop) apps: loopback redirect + PKCE.
//!
//! Flow: open the consent page in the system browser, catch the redirect on a
//! one-shot local HTTP listener, exchange the code for tokens, keep them in
//! Windows Credential Manager (see `secrets`).

use anyhow::{Context, Result, anyhow, bail};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";
/// youtube.upload for videos.insert and thumbnails.set; youtube.readonly for
/// videos.list (processingDetails is owner-only) and playlists.list;
/// youtube.force-ssl for playlistItems.insert and captions.insert.
/// Changing this list invalidates the cached token and forces a new login.
pub const SCOPES: &str = "https://www.googleapis.com/auth/youtube.upload \
                          https://www.googleapis.com/auth/youtube.readonly \
                          https://www.googleapis.com/auth/youtube.force-ssl";
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Deserialize, Clone)]
pub struct ClientSecret {
    pub client_id: String,
    pub client_secret: String,
}

#[derive(Deserialize)]
struct ClientSecretFile {
    installed: ClientSecret,
}

/// The client JSON of the official builds, set only while building them (see
/// docs/GOOGLE.md). It must never be in the repository: YouTube's policies
/// forbid API credentials in open source projects.
const BUILT_IN_CLIENT: Option<&str> = option_env!("UPLECH_OAUTH_CLIENT");

/// Where the OAuth client comes from.
#[derive(Clone)]
pub enum ClientSource {
    /// Compiled into an official build.
    BuiltIn,
    /// A `client_secret.json` chosen by whoever built the app from source.
    File(PathBuf),
}

impl ClientSource {
    /// The built-in client if this build has one, else `file` if it exists.
    pub fn find(file: PathBuf) -> Option<Self> {
        if has_built_in_client() {
            Some(Self::BuiltIn)
        } else {
            file.exists().then_some(Self::File(file))
        }
    }

    pub fn file(&self) -> Option<&Path> {
        match self {
            Self::BuiltIn => None,
            Self::File(path) => Some(path),
        }
    }

    pub fn load(&self) -> Result<ClientSecret> {
        match self {
            Self::BuiltIn => parse_client(BUILT_IN_CLIENT.unwrap_or_default()),
            Self::File(path) => load_client_secret(path),
        }
    }
}

pub fn has_built_in_client() -> bool {
    BUILT_IN_CLIENT.is_some_and(|json| !json.trim().is_empty())
}

/// Reads the `client_secret_*.json` downloaded from Google Cloud Console
/// (OAuth client of type "Desktop app").
pub fn load_client_secret(path: &Path) -> Result<ClientSecret> {
    let text = std::fs::read_to_string(path)
        .with_context(|| t!("{} okunamadı", "Could not read {}", path.display()))?;
    parse_client(&text)
}

fn parse_client(text: &str) -> Result<ClientSecret> {
    let file: ClientSecretFile = serde_json::from_str(text)
        .context(crate::i18n::l("client_secret.json içinde 'installed' bölümü yok (OAuth istemcisi 'Desktop app' olmalı)", "client_secret.json has no 'installed' section (the OAuth client must be a 'Desktop app')"))?;
    Ok(file.installed)
}

#[derive(Serialize, Deserialize)]
struct CachedToken {
    access_token: String,
    refresh_token: Option<String>,
    expires_at: u64,
    /// The SCOPES value the token was granted for; missing in old cache files.
    #[serde(default)]
    scopes: String,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: u64,
    refresh_token: Option<String>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Serializes token access across upload threads: one browser login and one
/// writer of the stored token at a time.
static TOKEN_LOCK: Mutex<()> = Mutex::new(());

/// Credential Manager entry holding the Google tokens as JSON.
const CREDENTIAL_TARGET: &str = "Uplech/google-oauth";
/// The entry used up to 0.3.0 (named YtUploader). Copied on first use and
/// left in place, since the old app may still be installed and using it.
const LEGACY_CREDENTIAL_TARGET: &str = "YtUploader/google-oauth";

/// Where the Google tokens live, plus old plaintext `token.json` files that
/// are imported once and then deleted.
#[derive(Clone)]
pub struct TokenStore {
    pub legacy_files: Vec<PathBuf>,
}

impl TokenStore {
    /// True when a login was saved before, so using the token opens no browser
    /// (unless Google revoked it).
    pub fn has_token(&self) -> bool {
        matches!(crate::secrets::read(CREDENTIAL_TARGET), Ok(Some(_)))
            || self.legacy_files.iter().any(|f| f.exists())
    }

    fn load(&self) -> Option<CachedToken> {
        if let Ok(Some(text)) = crate::secrets::read(CREDENTIAL_TARGET) {
            return serde_json::from_str(&text).ok();
        }
        // First run after the move: import token.json, then remove the plaintext file.
        for file in &self.legacy_files {
            let Some(token) = std::fs::read_to_string(file)
                .ok()
                .and_then(|t| serde_json::from_str::<CachedToken>(&t).ok())
            else {
                continue;
            };
            if self.save(&token).is_ok() {
                for file in &self.legacy_files {
                    let _ = std::fs::remove_file(file);
                }
            }
            return Some(token);
        }
        None
    }

    fn save(&self, token: &CachedToken) -> Result<()> {
        crate::secrets::write(CREDENTIAL_TARGET, &serde_json::to_string(token)?)
            .context(crate::i18n::l("Giriş bilgisi Kimlik Bilgisi Yöneticisi'ne kaydedilemedi", "Could not save the sign-in to Credential Manager"))
    }

    /// Signs out: forgets the stored tokens. Returns the one to give to
    /// [`revoke`], unless the old YtUploader still has a login: Google revokes
    /// the whole grant, which would sign that app out too.
    pub fn clear(&self) -> Result<Option<String>> {
        let token = self.load().map(|t| t.refresh_token.unwrap_or(t.access_token));
        for file in &self.legacy_files {
            let _ = std::fs::remove_file(file);
        }
        crate::secrets::delete(CREDENTIAL_TARGET)?;
        let shared = matches!(crate::secrets::read(LEGACY_CREDENTIAL_TARGET), Ok(Some(_)));
        Ok(token.filter(|_| !shared))
    }
}

/// Tells Google to withdraw the access behind `token`.
pub fn revoke(token: &str) -> Result<()> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()?
        .post(REVOKE_URL)
        .form(&[("token", token)])
        .send()?
        .error_for_status()?;
    Ok(())
}

/// Copies the old app's login to this app's entry, once, when this app has
/// none: called while migrating the old app's data. The old entry stays, so
/// a sign-out here does not touch the old app. Returns true when it copied.
pub fn import_legacy_login() -> bool {
    if matches!(crate::secrets::read(CREDENTIAL_TARGET), Ok(Some(_))) {
        return false;
    }
    match crate::secrets::read(LEGACY_CREDENTIAL_TARGET) {
        Ok(Some(text)) => crate::secrets::write(CREDENTIAL_TARGET, &text).is_ok(),
        _ => false,
    }
}

/// Returns a valid access token: stored, refreshed, or from a fresh browser login.
pub fn get_access_token(client: &ClientSecret, store: &TokenStore) -> Result<String> {
    // A panic elsewhere while holding the lock leaves no broken state here.
    let _guard = TOKEN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut cached) = store.load().filter(|t| t.scopes == SCOPES) {
        if cached.expires_at > now() + 60 {
            return Ok(cached.access_token);
        }
        if let Some(refresh_token) = cached.refresh_token.clone() {
            // A refresh can fail if the user revoked access; fall back to login.
            if let Ok(resp) = refresh(client, &refresh_token) {
                cached.access_token = resp.access_token;
                cached.expires_at = now() + resp.expires_in;
                store.save(&cached)?;
                return Ok(cached.access_token);
            }
        }
    }

    let resp = authorize(client)?;
    let token = CachedToken {
        access_token: resp.access_token,
        refresh_token: resp.refresh_token,
        expires_at: now() + resp.expires_in,
        scopes: SCOPES.to_owned(),
    };
    store.save(&token)?;
    Ok(token.access_token)
}

fn random_b64(len: usize) -> Result<String> {
    let mut buf = vec![0u8; len];
    getrandom::fill(&mut buf).map_err(|e| anyhow!("rastgele sayı üretilemedi: {e}"))?;
    Ok(URL_SAFE_NO_PAD.encode(buf))
}

fn authorize(client: &ClientSecret) -> Result<TokenResponse> {
    let listener = TcpListener::bind("127.0.0.1:0").context(crate::i18n::l("yerel port açılamadı", "could not open a local port"))?;
    let redirect_uri = format!("http://127.0.0.1:{}", listener.local_addr()?.port());

    let verifier = random_b64(32)?;
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let state = random_b64(16)?;

    let url = url::Url::parse_with_params(
        AUTH_URL,
        &[
            ("client_id", client.client_id.as_str()),
            ("redirect_uri", redirect_uri.as_str()),
            ("response_type", "code"),
            ("scope", SCOPES),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("state", state.as_str()),
            ("access_type", "offline"),
            ("prompt", "consent"),
        ],
    )?;
    open::that(url.as_str()).context(crate::i18n::l("tarayıcı açılamadı", "could not open the browser"))?;

    let params = wait_for_redirect(&listener)?;
    if let Some(err) = params.get("error") {
        bail!("{}", t!("Google yetkilendirmeyi reddetti: {err}", "Google denied the authorization: {err}"));
    }
    if params.get("state") != Some(&state) {
        bail!("{}", crate::i18n::l("OAuth state eşleşmedi", "OAuth state did not match"));
    }
    let code = params.get("code").ok_or_else(|| anyhow!("{}", crate::i18n::l("yanıtta code yok", "no code in the response")))?;

    let resp = reqwest::blocking::Client::new()
        .post(TOKEN_URL)
        .form(&[
            ("code", code.as_str()),
            ("client_id", client.client_id.as_str()),
            ("client_secret", client.client_secret.as_str()),
            ("redirect_uri", redirect_uri.as_str()),
            ("grant_type", "authorization_code"),
            ("code_verifier", verifier.as_str()),
        ])
        .send()?;
    parse_token_response(resp)
}

fn refresh(client: &ClientSecret, refresh_token: &str) -> Result<TokenResponse> {
    let resp = reqwest::blocking::Client::new()
        .post(TOKEN_URL)
        .form(&[
            ("client_id", client.client_id.as_str()),
            ("client_secret", client.client_secret.as_str()),
            ("refresh_token", refresh_token),
            ("grant_type", "refresh_token"),
        ])
        .send()?;
    parse_token_response(resp)
}

fn parse_token_response(resp: reqwest::blocking::Response) -> Result<TokenResponse> {
    let status = resp.status();
    let body = resp.text()?;
    if !status.is_success() {
        bail!("{}", t!("token isteği başarısız ({status}): {body}", "token request failed ({status}): {body}"));
    }
    Ok(serde_json::from_str(&body)?)
}

/// Accepts connections until one carries `code` or `error`, then answers it.
fn wait_for_redirect(listener: &TcpListener) -> Result<HashMap<String, String>> {
    listener.set_nonblocking(true)?;
    let deadline = Instant::now() + LOGIN_TIMEOUT;
    loop {
        let (mut stream, _) = match listener.accept() {
            Ok(conn) => conn,
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                if Instant::now() > deadline {
                    bail!("{}", crate::i18n::l("tarayıcıda giriş 5 dakika içinde tamamlanmadı", "sign-in in the browser did not finish within 5 minutes"));
                }
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        stream.set_nonblocking(false)?;

        let mut request_line = String::new();
        BufReader::new(&stream).read_line(&mut request_line)?;
        // e.g. "GET /?state=..&code=.. HTTP/1.1"
        let Some(target) = request_line.split_whitespace().nth(1) else {
            continue;
        };
        let url = url::Url::parse(&format!("http://127.0.0.1{target}"))?;
        let params: HashMap<String, String> = url.query_pairs().into_owned().collect();
        if !params.contains_key("code") && !params.contains_key("error") {
            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n");
            continue;
        }

        let message = if params.contains_key("code") {
            crate::i18n::l("Giriş tamam. Bu sekmeyi kapatıp uygulamaya dönebilirsin.", "Signed in. You can close this tab and return to the app.")
        } else {
            crate::i18n::l("Giriş iptal edildi.", "Sign-in was cancelled.")
        };
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n\
             <html><body style=\"font-family:sans-serif\"><h3>{message}</h3></body></html>"
        );
        return Ok(params);
    }
}
