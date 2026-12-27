//! YouTube Data API v3 resumable upload (videos.insert).
//! Protocol: https://developers.google.com/youtube/v3/guides/using_resumable_upload_protocol
//!
//! Supports pausing (between and inside chunks), resuming an earlier session
//! URI, and a live byte counter the UI reads for speed/ETA.

use anyhow::{Context, Result, anyhow, bail};
use reqwest::StatusCode;
use reqwest::blocking::{Body, Client, Response};
use reqwest::header::{CONTENT_LENGTH, CONTENT_RANGE, LOCATION, RANGE};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const INIT_URL: &str =
    "https://www.googleapis.com/upload/youtube/v3/videos?uploadType=resumable&part=snippet,status";
/// Must be a multiple of 256 KiB.
const CHUNK_SIZE: u64 = 8 * 1024 * 1024;
const MAX_RETRIES: u32 = 5;

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Privacy {
    #[default]
    Private,
    Unlisted,
    Public,
}

impl Privacy {
    pub fn api_value(self) -> &'static str {
        match self {
            Privacy::Private => "private",
            Privacy::Unlisted => "unlisted",
            Privacy::Public => "public",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct VideoMeta {
    pub title: String,
    pub description: String,
    pub privacy: Privacy,
    #[serde(default = "default_category")]
    pub category_id: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub made_for_kids: bool,
    /// RFC 3339 UTC. Set: the video stays private and YouTube publishes it then.
    #[serde(default)]
    pub publish_at: Option<String>,
    /// Applied after the upload (see `extras`).
    #[serde(default)]
    pub playlist_id: Option<String>,
    #[serde(default)]
    pub thumbnail: Option<PathBuf>,
    #[serde(default)]
    pub captions: Option<PathBuf>,
    #[serde(default)]
    pub caption_language: String,
}

fn default_category() -> String {
    crate::extras::DEFAULT_CATEGORY.into()
}

impl Default for VideoMeta {
    fn default() -> Self {
        Self {
            title: String::new(),
            description: String::new(),
            privacy: Privacy::default(),
            category_id: default_category(),
            tags: Vec::new(),
            made_for_kids: false,
            publish_at: None,
            playlist_id: None,
            thumbnail: None,
            captions: None,
            caption_language: String::new(),
        }
    }
}

// ---- Bandwidth limit, shared by all uploads ----

/// Bytes per second for all uploads together; 0 means no limit.
static RATE_LIMIT: AtomicU64 = AtomicU64::new(0);
/// Token bucket: (last refill, bytes that may be sent now; negative = debt).
static BUCKET: Mutex<Option<(Instant, f64)>> = Mutex::new(None);
/// With a limit, reads are cut to this size so the pacing stays smooth.
const THROTTLE_STEP: usize = 64 * 1024;

pub fn set_rate_limit(bytes_per_sec: u64) {
    RATE_LIMIT.store(bytes_per_sec, Ordering::Relaxed);
    *BUCKET.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Takes `n` bytes from the bucket and returns how long to wait before sending more.
fn throttle_delay(n: usize, limit: u64, now: Instant, bucket: &mut Option<(Instant, f64)>) -> Duration {
    let limit = limit as f64;
    let (last, tokens) = bucket.get_or_insert((now, limit));
    *tokens = (*tokens + now.duration_since(*last).as_secs_f64() * limit).min(limit) - n as f64;
    *last = now;
    if *tokens < 0.0 { Duration::from_secs_f64(-*tokens / limit) } else { Duration::ZERO }
}

fn throttle(n: usize) {
    let limit = RATE_LIMIT.load(Ordering::Relaxed);
    if limit == 0 || n == 0 {
        return;
    }
    let wait = throttle_delay(n, limit, Instant::now(), &mut BUCKET.lock().unwrap_or_else(|e| e.into_inner()));
    std::thread::sleep(wait);
}

/// Shared between the worker and the UI.
#[derive(Clone, Default)]
pub struct Controls {
    /// Bytes the server has (or is receiving right now).
    pub sent: Arc<AtomicU64>,
    /// Set by the UI to stop the upload as soon as possible.
    pub pause: Arc<AtomicBool>,
}

/// Returned (inside anyhow) when the upload stopped because of `Controls::pause`.
#[derive(Debug)]
pub struct Paused;

impl std::fmt::Display for Paused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(crate::i18n::l("duraklatıldı", "paused"))
    }
}

impl std::error::Error for Paused {}

fn mime_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("mp4" | "m4v") => "video/mp4",
        Some("mov") => "video/quicktime",
        Some("mkv") => "video/x-matroska",
        Some("webm") => "video/webm",
        Some("avi") => "video/x-msvideo",
        _ => "application/octet-stream",
    }
}

enum ChunkOutcome {
    Done(String),
    /// Server has bytes up to (exclusive) this offset.
    Resume(u64),
}

/// Chunk body that updates the live counter as hyper pulls bytes, and
/// aborts the request when pause is requested.
struct CountingReader {
    data: Vec<u8>,
    pos: usize,
    base: u64,
    controls: Controls,
}

impl Read for CountingReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.controls.pause.load(Ordering::Relaxed) {
            return Err(io::Error::other(Paused));
        }
        let limited = RATE_LIMIT.load(Ordering::Relaxed) > 0;
        let max = if limited { buf.len().min(THROTTLE_STEP) } else { buf.len() };
        let n = (&self.data[self.pos..]).read(&mut buf[..max])?;
        throttle(n);
        self.pos += n;
        self.controls
            .sent
            .store(self.base + self.pos as u64, Ordering::Relaxed);
        Ok(n)
    }
}

/// Uploads `path` and returns the new video id.
///
/// `token` is called before every request so long uploads survive the 1 h
/// access-token lifetime. `session` resumes an earlier session URI; if it has
/// expired the upload restarts from byte 0 and `on_note` says so.
/// `on_session` receives a newly opened session URI so it can be persisted.
pub fn upload(
    token: &dyn Fn() -> Result<String>,
    path: &Path,
    meta: &VideoMeta,
    session: Option<String>,
    controls: &Controls,
    mut on_session: impl FnMut(&str),
    mut on_note: impl FnMut(&str),
) -> Result<String> {
    let mut file = File::open(path).with_context(|| t!("{} açılamadı", "Could not open {}", path.display()))?;
    let total = file.metadata()?.len();
    if total == 0 {
        bail!("{}", crate::i18n::l("dosya boş", "file is empty"));
    }

    // 308 means "resume incomplete" here, not a redirect: never follow it.
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(300))
        .build()?;

    let mut offset = 0u64;
    let resumed = match session {
        Some(url) => match query_status(&client, &token()?, &url, total) {
            Ok(ChunkOutcome::Done(id)) => return Ok(id),
            Ok(ChunkOutcome::Resume(next)) => {
                offset = next;
                Some(url)
            }
            Err(e) if is_session_gone(&e) => {
                on_note(crate::i18n::l("Yükleme oturumunun süresi dolmuş, baştan yükleniyor", "The upload session expired, uploading from the start"));
                None
            }
            Err(e) => return Err(e),
        },
        None => None,
    };
    let session_url = match resumed {
        Some(url) => url,
        None => {
            let url = start_session(&client, &token()?, total, mime_for(path), meta)?;
            on_session(&url);
            url
        }
    };

    let mut retries = 0u32;
    controls.sent.store(offset, Ordering::Relaxed);
    while offset < total {
        if controls.pause.load(Ordering::Relaxed) {
            return Err(Paused.into());
        }
        let len = CHUNK_SIZE.min(total - offset);
        let mut chunk = vec![0u8; len as usize];
        file.seek(SeekFrom::Start(offset))?;
        file.read_exact(&mut chunk)?;
        let body = Body::sized(
            CountingReader {
                data: chunk,
                pos: 0,
                base: offset,
                controls: controls.clone(),
            },
            len,
        );

        let result = token().and_then(|token| {
            client
                .put(&session_url)
                .bearer_auth(token)
                .header(CONTENT_LENGTH, len)
                .header(
                    CONTENT_RANGE,
                    format!("bytes {}-{}/{}", offset, offset + len - 1, total),
                )
                .body(body)
                .send()
                .map_err(anyhow::Error::from)
                .and_then(handle_chunk_response)
        });

        match result {
            Ok(ChunkOutcome::Done(id)) => {
                controls.sent.store(total, Ordering::Relaxed);
                return Ok(id);
            }
            Ok(ChunkOutcome::Resume(next)) => {
                offset = next;
                retries = 0;
                controls.sent.store(offset, Ordering::Relaxed);
            }
            Err(_) if controls.pause.load(Ordering::Relaxed) => return Err(Paused.into()),
            Err(e) if is_retryable(&e) && retries < MAX_RETRIES => {
                retries += 1;
                std::thread::sleep(Duration::from_secs(1 << retries));
                // Ask the server how much it really has before resending.
                match query_status(&client, &token()?, &session_url, total)? {
                    ChunkOutcome::Done(id) => return Ok(id),
                    ChunkOutcome::Resume(next) => offset = next,
                }
                controls.sent.store(offset, Ordering::Relaxed);
            }
            Err(e) => return Err(e),
        }
    }
    bail!("{}", crate::i18n::l("yükleme bitti ama sunucu video kimliği dönmedi", "upload finished but the server returned no video id"))
}

fn start_session(
    client: &Client,
    access_token: &str,
    total: u64,
    mime: &str,
    meta: &VideoMeta,
) -> Result<String> {
    let mut body = json!({
        "snippet": {
            "title": crate::extras::clean_title(&meta.title),
            "description": meta.description,
            "categoryId": meta.category_id,
        },
        "status": {
            "privacyStatus": meta.privacy.api_value(),
            "selfDeclaredMadeForKids": meta.made_for_kids,
        },
    });
    if !meta.tags.is_empty() {
        body["snippet"]["tags"] = json!(meta.tags);
    }
    // publishAt only works on private videos.
    if let Some(at) = &meta.publish_at {
        body["status"]["privacyStatus"] = json!("private");
        body["status"]["publishAt"] = json!(at);
    }
    let resp = client
        .post(INIT_URL)
        .bearer_auth(access_token)
        .header("X-Upload-Content-Length", total)
        .header("X-Upload-Content-Type", mime)
        .json(&body)
        .send()?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text()?;
        if let Some(text) = limit_text(&body) {
            bail!("{text}");
        }
        bail!("{}", t!("yükleme oturumu açılamadı ({status}): {body}", "could not start the upload session ({status}): {body}"));
    }
    resp.headers()
        .get(LOCATION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
        .ok_or_else(|| anyhow!("{}", crate::i18n::l("yanıtta Location başlığı yok", "no Location header in the response")))
}

/// Explains Google's two daily limits, which the raw JSON error hides:
/// the app's API quota (shared by everyone using it) and the channel's own.
fn limit_text(body: &str) -> Option<&'static str> {
    let error = serde_json::from_str::<serde_json::Value>(body).ok()?;
    match error["error"]["errors"][0]["reason"].as_str()? {
        "quotaExceeded" | "dailyLimitExceeded" => Some(crate::i18n::l(
            "Uplech'in YouTube'dan aldığı günlük yükleme hakkı doldu. Hak, Pasifik saatiyle gece yarısı yenilenir; sonra yeniden dene.",
            "Uplech's daily upload allowance from YouTube is used up. It renews at midnight Pacific Time; try again after that.",
        )),
        "uploadLimitExceeded" => Some(crate::i18n::l(
            "Kanalın YouTube'daki yükleme sınırına ulaştı. Yarın yeniden dene.",
            "Your channel reached YouTube's upload limit. Try again tomorrow.",
        )),
        _ => None,
    }
}

fn query_status(
    client: &Client,
    access_token: &str,
    session_url: &str,
    total: u64,
) -> Result<ChunkOutcome> {
    let resp = client
        .put(session_url)
        .bearer_auth(access_token)
        .header(CONTENT_LENGTH, 0)
        .header(CONTENT_RANGE, format!("bytes */{total}"))
        .send()?;
    handle_chunk_response(resp)
}

#[derive(Debug)]
struct ServerError(StatusCode, String);

impl std::fmt::Display for ServerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&t!("sunucu hatası ({}): {}", "server error ({}): {}", self.0, self.1))
    }
}

impl std::error::Error for ServerError {}

fn is_retryable(err: &anyhow::Error) -> bool {
    if let Some(ServerError(status, _)) = err.downcast_ref::<ServerError>() {
        return status.is_server_error();
    }
    err.downcast_ref::<reqwest::Error>()
        .is_some_and(|e| e.is_timeout() || e.is_connect() || e.is_request() || e.is_body())
}

/// Session URIs expire (about a week); the server then answers 404 or 410.
fn is_session_gone(err: &anyhow::Error) -> bool {
    err.downcast_ref::<ServerError>().is_some_and(|ServerError(status, _)| {
        *status == StatusCode::NOT_FOUND || *status == StatusCode::GONE
    })
}

fn handle_chunk_response(resp: Response) -> Result<ChunkOutcome> {
    let status = resp.status();
    if status == StatusCode::OK || status == StatusCode::CREATED {
        let video: serde_json::Value = resp.json()?;
        let id = video["id"]
            .as_str()
            .ok_or_else(|| anyhow!("{}", crate::i18n::l("yanıtta video id yok", "no video id in the response")))?;
        return Ok(ChunkOutcome::Done(id.to_owned()));
    }
    if status == StatusCode::PERMANENT_REDIRECT {
        // "Range: bytes=0-12345" → next byte is 12346. No header → nothing stored yet.
        let next = resp
            .headers()
            .get(RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit('-').next())
            .and_then(|end| end.parse::<u64>().ok())
            .map_or(0, |end| end + 1);
        return Ok(ChunkOutcome::Resume(next));
    }
    let body = resp.text().unwrap_or_default();
    Err(ServerError(status, body).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daily_limits_are_explained() {
        let body = |reason: &str| format!(r#"{{"error":{{"code":403,"errors":[{{"reason":"{reason}"}}]}}}}"#);
        assert!(limit_text(&body("quotaExceeded")).is_some());
        assert_ne!(limit_text(&body("quotaExceeded")), limit_text(&body("uploadLimitExceeded")));
        assert_eq!(limit_text(&body("forbidden")), None);
        assert_eq!(limit_text("<html>"), None);
    }

    #[test]
    fn bucket_allows_a_burst_then_paces() {
        let t0 = Instant::now();
        let mut bucket = None;
        // 1000 B/s: the first 1000 bytes go at once.
        assert_eq!(throttle_delay(1000, 1000, t0, &mut bucket), Duration::ZERO);
        // 500 more right away: wait half a second.
        assert_eq!(throttle_delay(500, 1000, t0, &mut bucket), Duration::from_millis(500));
        // After 2 s the debt is paid and the bucket is full again, not more.
        let t2 = t0 + Duration::from_secs(2);
        assert_eq!(throttle_delay(1000, 1000, t2, &mut bucket), Duration::ZERO);
        assert_eq!(throttle_delay(100, 1000, t2, &mut bucket), Duration::from_millis(100));
    }
}
