//! Upload queue: persisted job records (state.json), the per-job worker that
//! runs on its own thread, and the live ETA estimators the UI ticks.

use crate::oauth;
use crate::status::{self, Phase};
use crate::sync::{AfterUpload, FileKey, SyncFolder};
use crate::upload::{self, Controls, Paused, VideoMeta};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, UNIX_EPOCH};

/// How often to ask YouTube about processing (videos.list costs 1 quota unit).
const POLL_INTERVAL: Duration = Duration::from_secs(10);
/// Stop watching after this long; the video keeps processing on YouTube.
const POLL_TIMEOUT: Duration = Duration::from_secs(60 * 60);
/// Give up after this many failed status queries in a row.
const MAX_POLL_ERRORS: u32 = 5;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Stage {
    Queued,
    Uploading,
    Paused,
    Processing,
    Done,
    Failed,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct JobRecord {
    pub id: u64,
    pub path: PathBuf,
    pub meta: VideoMeta,
    /// Size and mtime at enqueue time: a changed file cannot resume a session.
    pub size: u64,
    pub modified: u64,
    /// Resumable session URI. Anyone holding it can upload into the session.
    pub session_url: Option<String>,
    pub video_id: Option<String>,
    pub stage: Stage,
    pub message: String,
    /// Set for jobs created by folder sync; manual uploads keep their file.
    #[serde(default)]
    pub after: Option<AfterUpload>,
    /// YouTube's thumbnail, downloaded next to the state file once processing made one.
    #[serde(default)]
    pub thumbnail: Option<PathBuf>,
    /// Custom thumbnail, playlist and captions were applied (or tried).
    #[serde(default)]
    pub extras_done: bool,
    /// What those steps reported.
    #[serde(default)]
    pub extras_note: Option<String>,
}

fn file_stamp(path: &Path) -> Result<(u64, u64)> {
    let meta = std::fs::metadata(path).with_context(|| t!("{} okunamadı", "Could not read {}", path.display()))?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    Ok((meta.len(), modified))
}

impl JobRecord {
    /// On YouTube already: finished, or still processing (which needs no
    /// upload session and only restarts its read-only watch).
    pub fn is_uploaded(&self) -> bool {
        self.video_id.is_some() && matches!(self.stage, Stage::Done | Stage::Processing) && self.session_url.is_none()
    }

    pub fn new(id: u64, path: PathBuf, meta: VideoMeta) -> Result<Self> {
        let (size, modified) = file_stamp(&path)?;
        Ok(Self {
            id,
            path,
            meta,
            size,
            modified,
            session_url: None,
            video_id: None,
            stage: Stage::Queued,
            message: crate::i18n::l("Sırada", "Queued").into(),
            after: None,
            thumbnail: None,
            extras_done: false,
            extras_note: None,
        })
    }

    /// For sync jobs: the stamp the folder scan saw, no second stat needed.
    pub fn from_key(id: u64, key: &FileKey, meta: VideoMeta, after: AfterUpload) -> Self {
        Self {
            id,
            path: key.path.clone(),
            meta,
            size: key.size,
            modified: key.modified,
            session_url: None,
            video_id: None,
            stage: Stage::Queued,
            message: crate::i18n::l("Sırada (klasör senkronu)", "Queued (folder sync)").into(),
            after: Some(after),
            thumbnail: None,
            extras_done: false,
            extras_note: None,
        }
    }

    fn file_changed(&self) -> bool {
        file_stamp(&self.path).map_or(true, |stamp| stamp != (self.size, self.modified))
    }
}

/// The Settings > Theme choice.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
pub enum ThemeChoice {
    /// Follow Windows' light / dark app mode, also when it changes.
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    pub const ALL: [ThemeChoice; 3] = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark];

    pub fn label(self) -> &'static str {
        match self {
            ThemeChoice::System => crate::i18n::l("Sistem", "System"),
            ThemeChoice::Light => crate::i18n::l("Açık", "Light"),
            ThemeChoice::Dark => crate::i18n::l("Koyu", "Dark"),
        }
    }
}

/// Everything persisted between runs.
#[derive(Serialize, Deserialize)]
pub struct Saved {
    /// Up to 0.4.0 the only theme setting; read through [`Saved::theme_choice`].
    #[serde(default)]
    pub dark: bool,
    /// None in files from before the System choice existed.
    #[serde(default)]
    pub theme: Option<ThemeChoice>,
    #[serde(default = "default_parallel")]
    pub max_parallel: usize,
    #[serde(default)]
    pub jobs: Vec<JobRecord>,
    #[serde(default)]
    pub folders: Vec<SyncFolder>,
    /// Every file sync has queued (or recorded as already present).
    #[serde(default)]
    pub seen: Vec<FileKey>,
    /// Settings: visibility and after-upload action that new uploads and
    /// new sync folders start with.
    #[serde(default)]
    pub default_privacy: crate::upload::Privacy,
    #[serde(default)]
    pub default_after: AfterUpload,
    #[serde(default)]
    pub language: crate::i18n::Language,
    #[serde(default)]
    pub sync_paused: bool,
    /// Settings: category, tags and audience new videos start with.
    #[serde(default)]
    pub video_defaults: VideoDefaults,
    /// The channel's playlists as (id, title), from the last refresh.
    #[serde(default)]
    pub playlists: Vec<(String, String)>,
    #[serde(default = "yes")]
    pub notifications: bool,
    #[serde(default)]
    pub close_to_tray: bool,
    /// Upload bandwidth limit in bytes per second; 0 = none.
    #[serde(default)]
    pub rate_limit: u64,
    /// The version whose changelog was last shown; None before 0.3.0.
    #[serde(default)]
    pub last_seen_version: Option<String>,
    /// "Skip this version" in the update dialog.
    #[serde(default)]
    pub skipped_version: Option<String>,
    /// Seconds between folder scans; one of `sync::SCAN_STEPS`.
    #[serde(default = "default_scan_secs")]
    pub scan_secs: u64,
    /// Turns animations off even when Windows allows them.
    #[serde(default)]
    pub reduce_motion: bool,
    /// The first-run welcome screens were finished or skipped. Files from
    /// before they existed count as done; only a first install shows them.
    #[serde(default = "yes")]
    pub onboarding_done: bool,
    #[serde(default)]
    pub star: StarRequest,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Serialize, Deserialize)]
pub struct VideoDefaults {
    pub category_id: String,
    pub tags: String,
    pub made_for_kids: bool,
}

impl Default for VideoDefaults {
    fn default() -> Self {
        Self { category_id: crate::extras::DEFAULT_CATEGORY.into(), tags: String::new(), made_for_kids: false }
    }
}

fn default_parallel() -> usize {
    2
}

fn default_scan_secs() -> u64 {
    crate::sync::SCAN_STEPS[0]
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            dark: false,
            theme: None,
            max_parallel: default_parallel(),
            jobs: Vec::new(),
            folders: Vec::new(),
            seen: Vec::new(),
            default_privacy: Default::default(),
            default_after: AfterUpload::default(),
            language: Default::default(),
            sync_paused: false,
            video_defaults: VideoDefaults::default(),
            playlists: Vec::new(),
            notifications: true,
            close_to_tray: false,
            rate_limit: 0,
            last_seen_version: None,
            skipped_version: None,
            scan_secs: default_scan_secs(),
            reduce_motion: false,
            onboarding_done: false,
            star: StarRequest::default(),
        }
    }
}

impl Saved {
    /// The theme to use. Old files keep a chosen dark theme; their light
    /// theme was only the default, so it becomes System.
    pub fn theme_choice(&self) -> ThemeChoice {
        self.theme.unwrap_or(if self.dark { ThemeChoice::Dark } else { ThemeChoice::System })
    }
}

/// Loads state; jobs cut off by the previous exit come back paused.
pub fn load(path: &Path) -> Saved {
    let mut saved: Saved = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    for job in &mut saved.jobs {
        if matches!(job.stage, Stage::Uploading | Stage::Queued) {
            job.stage = Stage::Paused;
            job.message = crate::i18n::l("Yarım kaldı. Devam et ile kaldığı yerden sürer", "Interrupted. Resume continues where it stopped").into();
        }
    }
    saved
}

/// Asks once for a star on GitHub, after the app was opened on several days.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StarRequest {
    days: u32,
    last_day: u64,
    pub asked: bool,
}

impl StarRequest {
    const DAYS_BEFORE: u32 = 5;

    /// Counts `today` (days since 1970) as a day of use and says whether it is time to ask.
    pub fn record(&mut self, today: u64) -> bool {
        if self.asked {
            return false;
        }
        if self.last_day != today {
            self.last_day = today;
            self.days += 1;
        }
        self.days >= Self::DAYS_BEFORE
    }
}

/// Writes atomically (temp file + rename) so a crash never leaves half a file.
pub fn save(path: &Path, saved: &Saved) -> Result<()> {
    // A first install has no data folder until the first save.
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(saved)?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Messages from a job's worker thread to the UI, tagged with the job id.
pub enum Event {
    Note(String),
    SessionStarted(String),
    Uploaded(String),
    Processing(Phase),
    Paused,
    /// Processing watch ended without a final answer (timeout / query errors).
    StoppedWatching(String),
    Failed(String),
    /// Outcome of the after-upload action on the local file.
    FileAction(String),
    /// YouTube's thumbnail, saved to this local file.
    Thumbnail(PathBuf),
    /// Custom thumbnail / playlist / captions finished; the line says how.
    Extras(String),
    /// Not tied to a job (id 0): the channel's playlists, or why they could not be read.
    Playlists(Result<Vec<(String, String)>, String>),
    /// Id 0: GitHub's release list, newest first. `manual` checks report "up to date" too.
    UpdateChecked { result: Result<Vec<crate::update::Release>, String>, manual: bool },
    /// Id 0: the update file was downloaded (or why not).
    UpdateDownloaded(Result<PathBuf, String>),
    /// Id 0: signing out could not reach Google to revoke the access.
    RevokeFailed(String),
}

pub struct Env {
    pub secret_path: PathBuf,
    pub tokens: oauth::TokenStore,
    /// Where downloaded thumbnails go.
    pub thumbnail_dir: PathBuf,
}

/// Uploads (or resumes) the job, then polls processing until it ends.
/// A job that already has a video id only polls.
pub fn run(env: Env, job: JobRecord, controls: Controls, tx: async_channel::Sender<(u64, Event)>) {
    let send = |event| {
        let _ = tx.send_blocking((job.id, event));
    };
    if let Err(e) = run_inner(&env, &job, &controls, &send) {
        if e.downcast_ref::<Paused>().is_some() {
            send(Event::Paused);
        } else {
            send(Event::Failed(format!("{e:#}")));
        }
    }
}

fn run_inner(env: &Env, job: &JobRecord, controls: &Controls, send: &dyn Fn(Event)) -> Result<()> {
    let secret = oauth::load_client_secret(&env.secret_path)?;
    let token = || oauth::get_access_token(&secret, &env.tokens);

    let id = match &job.video_id {
        Some(id) => id.clone(),
        None => {
            let session = if job.session_url.is_some() && job.file_changed() {
                send(Event::Note(crate::i18n::l("Dosya değişmiş, baştan yükleniyor", "The file changed, uploading from the start").into()));
                None
            } else {
                job.session_url.clone()
            };
            // token() may open the browser for a Google login before bytes flow.
            send(Event::Note(
                if session.is_some() {
                    crate::i18n::l("Devam ediliyor… (gerekirse tarayıcıda Google girişi açılır)", "Resuming… (Google sign-in opens in the browser if needed)")
                } else {
                    crate::i18n::l("Başlıyor… (gerekirse tarayıcıda Google girişi açılır)", "Starting… (Google sign-in opens in the browser if needed)")
                }
                .into(),
            ));
            let id = upload::upload(
                &token,
                &job.path,
                &job.meta,
                session,
                controls,
                |url| send(Event::SessionStarted(url.to_owned())),
                |note| send(Event::Note(note.to_owned())),
            )?;
            send(Event::Uploaded(id.clone()));
            id
        }
    };
    if !job.extras_done && crate::extras::has_extras(&job.meta) {
        let note = match token() {
            Ok(token) => crate::extras::apply(&token, &id, &job.meta),
            Err(e) => format!("{e:#}"),
        };
        send(Event::Extras(note));
    }

    let started = Instant::now();
    let mut errors = 0;
    // A local Explorer thumbnail does not count: YouTube's replaces it.
    let mut have_thumbnail = crate::thumbs::is_youtube(job.thumbnail.as_ref(), &id);
    loop {
        std::thread::sleep(POLL_INTERVAL);
        if started.elapsed() > POLL_TIMEOUT {
            send(Event::StoppedWatching(
                crate::i18n::l("1 saattir işleniyor; takibi bıraktım, durumu YouTube Studio'dan izle", "Still processing after 1 hour; stopped watching. Check YouTube Studio for the status.").into(),
            ));
            return Ok(());
        }
        match token().and_then(|token| status::fetch(&token, &id)) {
            Ok((phase, thumbnail_url)) => {
                errors = 0;
                if let (Some(url), false) = (thumbnail_url, have_thumbnail) {
                    match download_thumbnail(&url, &env.thumbnail_dir, &id) {
                        Ok(path) => {
                            have_thumbnail = true;
                            send(Event::Thumbnail(path));
                        }
                        Err(e) => eprintln!("thumbnail: {e:#}"),
                    }
                }
                let succeeded = matches!(phase, Phase::Succeeded);
                let done = !matches!(phase, Phase::Processing { .. });
                send(Event::Processing(phase));
                if succeeded {
                    if let Some(note) = after_upload(job) {
                        send(Event::FileAction(note));
                    }
                }
                if done {
                    return Ok(());
                }
            }
            Err(e) if errors + 1 < MAX_POLL_ERRORS => {
                errors += 1;
                eprintln!("durum sorgusu hatası ({errors}): {e:#}");
            }
            Err(e) => {
                send(Event::StoppedWatching(t!("işlenme durumu alınamadı: {e:#}", "could not get processing status: {e:#}")));
                return Ok(());
            }
        }
    }
}

/// For a finished video that has no local thumbnail yet: one status query,
/// then the download. Runs only with a cached token, so it never opens a
/// browser sign-in on its own.
pub fn fetch_missing_thumbnail(env: Env, job_id: u64, video_id: String, tx: async_channel::Sender<(u64, Event)>) {
    if !env.tokens.has_token() {
        return;
    }
    let result = oauth::load_client_secret(&env.secret_path)
        .and_then(|secret| oauth::get_access_token(&secret, &env.tokens))
        .and_then(|token| status::fetch(&token, &video_id))
        .and_then(|(_, url)| match url {
            Some(url) => download_thumbnail(&url, &env.thumbnail_dir, &video_id).map(Some),
            None => Ok(None),
        });
    match result {
        Ok(Some(path)) => {
            let _ = tx.send_blocking((job_id, Event::Thumbnail(path)));
        }
        Ok(None) => {}
        Err(e) => eprintln!("thumbnail: {e:#}"),
    }
}

/// Saves the thumbnail as `<dir>/<video id>.jpg`. The URL is a public i.ytimg.com
/// address, so no token is sent with it.
fn download_thumbnail(url: &str, dir: &Path, video_id: &str) -> Result<PathBuf> {
    let bytes = reqwest::blocking::get(url)?.error_for_status()?.bytes()?;
    std::fs::create_dir_all(dir)?;
    let path = crate::thumbs::youtube_path(dir, video_id);
    std::fs::write(&path, &bytes)?;
    Ok(path)
}

/// Runs the sync job's after-upload action once YouTube has finished processing.
/// Delete and Trash only touch the exact file that was uploaded: if its size or
/// modification time changed since the upload, or it is gone, nothing happens.
fn after_upload(job: &JobRecord) -> Option<String> {
    let after = job.after?;
    if after != AfterUpload::MarkDone && job.file_changed() {
        return Some(crate::i18n::l("Dosya yüklemeden sonra değişmiş ya da taşınmış; silinmedi", "The file changed or moved after the upload; not deleted").into());
    }
    Some(match after {
        AfterUpload::MarkDone => crate::i18n::l("Dosya yerinde bırakıldı, yüklendi olarak işaretlendi", "File left in place and marked as uploaded").into(),
        AfterUpload::Trash => match trash::delete(&job.path) {
            Ok(()) => crate::i18n::l("Dosya Geri Dönüşüm Kutusu'na taşındı", "File moved to the Recycle Bin").into(),
            Err(e) => t!("Dosya silinemedi: {e}", "Could not delete the file: {e}"),
        },
        AfterUpload::Delete => match std::fs::remove_file(&job.path) {
            Ok(()) => crate::i18n::l("Dosya kalıcı olarak silindi", "File deleted permanently").into(),
            Err(e) => t!("Dosya silinemedi: {e}", "Could not delete the file: {e}"),
        },
    })
}

/// Smoothed transfer rate from periodic (time, bytes) samples.
#[derive(Default)]
pub struct RateEstimator {
    last: Option<(Instant, u64)>,
    rate: f64,
}

impl RateEstimator {
    /// Ignores samples closer than 0.4 s; a counter going backwards (server
    /// asked to resend) restarts the estimate.
    pub fn sample(&mut self, now: Instant, value: u64) {
        if let Some((t, v)) = self.last {
            let dt = now.duration_since(t).as_secs_f64();
            if dt < 0.4 {
                return;
            }
            if value < v {
                self.rate = 0.0;
            } else {
                let instant = (value - v) as f64 / dt;
                self.rate = if self.rate == 0.0 { instant } else { 0.7 * self.rate + 0.3 * instant };
            }
        }
        self.last = Some((now, value));
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Bytes per second.
    pub fn rate(&self) -> f64 {
        self.rate
    }

    pub fn eta(&self, remaining: u64) -> Option<Duration> {
        (self.rate > 1.0).then(|| Duration::from_secs_f64(remaining as f64 / self.rate))
    }
}

/// Processing ETA: YouTube's own estimate when given, else extrapolated from
/// the percentage trend. Counts down between polls.
#[derive(Default)]
pub struct ProcessingEta {
    deadline: Option<Instant>,
    first: Option<(Instant, f32)>,
}

impl ProcessingEta {
    pub fn update(&mut self, now: Instant, percent: Option<f32>, time_left_secs: Option<u64>) {
        if let Some(secs) = time_left_secs {
            self.deadline = Some(now + Duration::from_secs(secs));
            return;
        }
        let Some(p) = percent else { return };
        match self.first {
            None => self.first = Some((now, p)),
            Some((t0, p0)) if p > p0 + 0.5 => {
                let elapsed = now.duration_since(t0).as_secs_f64();
                let remaining = elapsed * f64::from(100.0 - p) / f64::from(p - p0);
                self.deadline = Some(now + Duration::from_secs_f64(remaining.max(0.0)));
            }
            Some(_) => {}
        }
    }

    pub fn remaining(&self, now: Instant) -> Option<Duration> {
        self.deadline.map(|d| d.saturating_duration_since(now))
    }
}

pub fn format_duration(d: Duration) -> String {
    let s = d.as_secs();
    match s {
        0..=59 => t!("~{} sn", "~{} s", s),
        60..=3599 => t!("~{} dk {} sn", "~{} min {} s", s / 60, s % 60),
        _ => t!("~{} sa {} dk", "~{} h {} min", s / 3600, (s % 3600) / 60),
    }
}

pub fn format_mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1e6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_creates_the_data_folder() {
        let dir = std::env::temp_dir().join(format!("uplech-fresh-{}", std::process::id())).join("Uplech");
        save(&dir.join("state.json"), &Saved::default()).unwrap();
        assert!(dir.join("state.json").exists());
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn star_is_asked_once_after_several_days() {
        let mut star = StarRequest::default();
        assert!(!star.record(10));
        assert!(!star.record(10));
        for day in [11, 12, 20] {
            assert!(!star.record(day));
        }
        assert!(star.record(21));
        star.asked = true;
        assert!(!star.record(22));
    }

    #[test]
    fn theme_defaults_to_system_and_old_files_keep_dark() {
        let parse = |json: &str| serde_json::from_str::<Saved>(json).unwrap().theme_choice();
        assert_eq!(Saved::default().theme_choice(), ThemeChoice::System);
        assert_eq!(parse("{}"), ThemeChoice::System);
        assert_eq!(parse(r#"{"dark":false}"#), ThemeChoice::System);
        assert_eq!(parse(r#"{"dark":true}"#), ThemeChoice::Dark);
        assert_eq!(parse(r#"{"dark":true,"theme":"Light"}"#), ThemeChoice::Light);
    }

    #[test]
    fn only_a_first_install_shows_onboarding() {
        assert!(!Saved::default().onboarding_done);
        let old: Saved = serde_json::from_str("{}").unwrap();
        assert!(old.onboarding_done);
        assert_eq!(old.scan_secs, 15);
        assert!(!old.reduce_motion);
    }

    #[test]
    fn rate_smooths_and_resets_on_rewind() {
        let t0 = Instant::now();
        let mut r = RateEstimator::default();
        r.sample(t0, 0);
        r.sample(t0 + Duration::from_secs(1), 1_000_000);
        assert_eq!(r.rate(), 1_000_000.0);
        r.sample(t0 + Duration::from_secs(2), 3_000_000);
        assert_eq!(r.rate(), 0.7 * 1_000_000.0 + 0.3 * 2_000_000.0);
        assert_eq!(r.eta(1_300_000), Some(Duration::from_secs(1)));
        r.sample(t0 + Duration::from_secs(3), 500_000);
        assert_eq!(r.rate(), 0.0);
        assert_eq!(r.eta(1), None);
    }

    #[test]
    fn rate_ignores_too_close_samples() {
        let t0 = Instant::now();
        let mut r = RateEstimator::default();
        r.sample(t0, 0);
        r.sample(t0 + Duration::from_millis(100), 999);
        assert_eq!(r.rate(), 0.0);
    }

    #[test]
    fn processing_eta_prefers_youtube_estimate() {
        let t0 = Instant::now();
        let mut e = ProcessingEta::default();
        e.update(t0, Some(10.0), Some(120));
        assert_eq!(e.remaining(t0 + Duration::from_secs(20)), Some(Duration::from_secs(100)));
        assert_eq!(e.remaining(t0 + Duration::from_secs(500)), Some(Duration::ZERO));
    }

    #[test]
    fn processing_eta_extrapolates_from_percent() {
        let t0 = Instant::now();
        let mut e = ProcessingEta::default();
        e.update(t0, Some(10.0), None);
        assert_eq!(e.remaining(t0), None);
        // 10% → 30% in 20 s: 70% left takes 70 s.
        let t1 = t0 + Duration::from_secs(20);
        e.update(t1, Some(30.0), None);
        assert_eq!(e.remaining(t1), Some(Duration::from_secs(70)));
    }

    #[test]
    fn interrupted_jobs_load_paused() {
        let dir = std::env::temp_dir().join(format!("uplech-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("state.json");
        let mut job = JobRecord {
            id: 1,
            path: "a.mp4".into(),
            meta: VideoMeta { title: "a".into(), ..VideoMeta::default() },
            size: 1,
            modified: 1,
            session_url: Some("https://example.invalid/s".into()),
            video_id: None,
            stage: Stage::Uploading,
            message: String::new(),
            after: None,
            thumbnail: None,
            extras_done: false,
            extras_note: None,
        };
        let mut processing = job.clone();
        processing.id = 2;
        processing.stage = Stage::Processing;
        job.stage = Stage::Uploading;
        save(&path, &Saved { dark: true, max_parallel: 3, jobs: vec![job, processing], ..Saved::default() }).unwrap();

        let loaded = load(&path);
        assert!(loaded.dark);
        assert_eq!(loaded.max_parallel, 3);
        assert_eq!(loaded.jobs[0].stage, Stage::Paused);
        assert_eq!(loaded.jobs[0].session_url.as_deref(), Some("https://example.invalid/s"));
        assert_eq!(loaded.jobs[1].stage, Stage::Processing);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_uploaded_videos_leave_the_queue_file() {
        let mut job = JobRecord {
            id: 1,
            path: "a.mp4".into(),
            meta: VideoMeta::default(),
            size: 1,
            modified: 1,
            session_url: None,
            video_id: Some("abc".into()),
            stage: Stage::Processing,
            message: String::new(),
            after: None,
            thumbnail: None,
            extras_done: false,
            extras_note: None,
        };
        assert!(job.is_uploaded());
        job.stage = Stage::Done;
        assert!(job.is_uploaded());
        job.stage = Stage::Paused;
        assert!(!job.is_uploaded());
        job.stage = Stage::Processing;
        job.session_url = Some("https://example.invalid/s".into());
        assert!(!job.is_uploaded());
        job.session_url = None;
        job.video_id = None;
        assert!(!job.is_uploaded());
    }

    #[test]
    fn delete_never_touches_a_changed_or_missing_file() {
        let mut job = JobRecord {
            id: 1,
            path: std::env::temp_dir().join("uplech-definitely-missing.mp4"),
            meta: VideoMeta { title: "a".into(), ..VideoMeta::default() },
            size: 10,
            modified: 1,
            session_url: None,
            video_id: Some("x".into()),
            stage: Stage::Done,
            message: String::new(),
            after: Some(AfterUpload::Trash),
            thumbnail: None,
            extras_done: false,
            extras_note: None,
        };
        assert!(after_upload(&job).unwrap().contains("silinmedi"));
        job.after = Some(AfterUpload::Delete);
        assert!(after_upload(&job).unwrap().contains("silinmedi"));
        job.after = Some(AfterUpload::MarkDone);
        assert!(after_upload(&job).unwrap().contains("işaretlendi"));
        job.after = None;
        assert!(after_upload(&job).is_none());
    }

    #[test]
    fn delete_removes_the_unchanged_file() {
        let path = std::env::temp_dir().join(format!("uplech-del-{}.mp4", std::process::id()));
        std::fs::write(&path, b"video").unwrap();
        let mut job = JobRecord::new(7, path.clone(), VideoMeta { title: "a".into(), ..VideoMeta::default() }).unwrap();
        job.after = Some(AfterUpload::Delete);
        assert!(after_upload(&job).unwrap().contains("kalıcı"));
        assert!(!path.exists());
    }
}
