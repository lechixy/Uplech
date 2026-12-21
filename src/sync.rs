//! Folder sync: find video files in watched folders that are new since the
//! last check and have finished being written.
//!
//! A file is identified by path + size + mtime ([`FileKey`]). Every key ever
//! queued is remembered ("seen"), so a file is uploaded once; a file replaced
//! with new content gets a new key and is uploaded again.

use crate::upload::Privacy;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Container formats YouTube accepts (https://support.google.com/youtube/troubleshooter/2888402).
pub const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "m4v", "mov", "avi", "wmv", "flv", "webm", "mkv", "mpg", "mpeg", "3gp", "3gpp",
    "mts", "m2ts",
];

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum AfterUpload {
    /// Delete the local file permanently (no Recycle Bin) once YouTube
    /// finished processing. The default for new sync folders.
    Delete,
    /// Move the local file to the Recycle Bin once YouTube finished processing.
    Trash,
    /// Keep the file; it is remembered as uploaded and never sent again.
    MarkDone,
}

impl AfterUpload {
    pub const ALL: [AfterUpload; 3] = [AfterUpload::Delete, AfterUpload::Trash, AfterUpload::MarkDone];

    pub fn label(self) -> &'static str {
        match self {
            AfterUpload::Delete => crate::i18n::l("Kalıcı olarak sil", "Delete permanently"),
            AfterUpload::Trash => crate::i18n::l("Geri Dönüşüm Kutusu'na taşı", "Move to the Recycle Bin"),
            AfterUpload::MarkDone => crate::i18n::l("Dosyayı bırak, yüklendi say", "Keep the file, mark as uploaded"),
        }
    }
}

impl Default for AfterUpload {
    fn default() -> Self {
        AfterUpload::Delete
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SyncFolder {
    pub id: u64,
    pub path: PathBuf,
    pub privacy: Privacy,
    pub after: AfterUpload,
    pub enabled: bool,
    /// When true, the next scan only records what is already there.
    #[serde(default)]
    pub baseline_pending: bool,
    /// Video title; see [`render_title`] for the placeholders.
    #[serde(default = "default_template")]
    pub title_template: String,
    /// Playlist new videos from this folder are added to.
    #[serde(default)]
    pub playlist_id: Option<String>,
}

pub const DEFAULT_TEMPLATE: &str = "{name}";

fn default_template() -> String {
    DEFAULT_TEMPLATE.into()
}

/// Fills a title template: {name} = file name without extension,
/// {folder} = the file's folder name, {date} = the file's date (YYYY-MM-DD).
/// The folder scan intervals offered in Settings, in seconds: 15 s to a day.
pub const SCAN_STEPS: [u64; 13] = [15, 30, 60, 300, 900, 1800, 3600, 3 * 3600, 6 * 3600, 12 * 3600, 86400, 2 * 86400, 7 * 86400];

/// The step closest to `secs`, so a hand-edited value still lands on the slider.
pub fn scan_step_index(secs: u64) -> usize {
    SCAN_STEPS
        .iter()
        .enumerate()
        .min_by_key(|(_, s)| s.abs_diff(secs))
        .map(|(i, _)| i)
        .unwrap_or(0)
}

/// "15 sn", "3 saat", "1 gün" or "15 s", "3 h", "1 day".
pub fn interval_label(secs: u64) -> String {
    use crate::i18n::l;
    let (n, tr, en, en_many) = if secs >= 86400 && secs % 86400 == 0 {
        (secs / 86400, "gün", "day", "days")
    } else if secs >= 3600 && secs % 3600 == 0 {
        (secs / 3600, "saat", "hour", "hours")
    } else if secs >= 60 && secs % 60 == 0 {
        (secs / 60, "dk", "min", "min")
    } else {
        (secs, "sn", "s", "s")
    };
    format!("{n} {}", l(tr, if n == 1 { en } else { en_many }))
}

pub fn render_title(template: &str, path: &Path, modified_unix: u64) -> String {
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = path
        .parent()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (y, m, d) = crate::extras::civil_from_days((modified_unix / 86400) as i64);
    let template = if template.trim().is_empty() { DEFAULT_TEMPLATE } else { template };
    let title = template
        .replace("{name}", &name)
        .replace("{folder}", &folder)
        .replace("{date}", &format!("{y:04}-{m:02}-{d:02}"));
    crate::extras::clean_title(&title)
}

#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Debug)]
pub struct FileKey {
    pub path: PathBuf,
    pub size: u64,
    pub modified: u64,
}

pub struct Found {
    pub key: FileKey,
    /// Another process still has the file open (e.g. a recorder or a copy).
    pub locked: bool,
}

pub fn is_video(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| VIDEO_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Lists video files directly inside `dir` (not subfolders). Blocking I/O.
pub fn scan(dir: &Path) -> Result<Vec<Found>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).with_context(|| t!("{} okunamadı", "Could not read {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() || !is_video(&path) {
            continue;
        }
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        let locked = is_locked(&path);
        found.push(Found { key: FileKey { path, size: meta.len(), modified }, locked });
    }
    found.sort_by(|a, b| a.key.path.cmp(&b.key.path));
    Ok(found)
}

#[cfg(windows)]
fn is_locked(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    // share_mode(0) = exclusive: fails while any other handle is open.
    std::fs::OpenOptions::new().read(true).share_mode(0).open(path).is_err()
}

#[cfg(not(windows))]
fn is_locked(_: &Path) -> bool {
    false
}

/// Picks files to upload now. A new file must look the same in two
/// consecutive scans and not be locked; `pending` carries the previous scan.
pub fn ready(
    found: Vec<Found>,
    seen: &HashSet<FileKey>,
    pending: &mut HashMap<PathBuf, FileKey>,
) -> Vec<FileKey> {
    let mut next_pending = HashMap::new();
    let mut ready = Vec::new();
    for f in found {
        if seen.contains(&f.key) || f.key.size == 0 {
            continue;
        }
        if !f.locked && pending.get(&f.key.path) == Some(&f.key) {
            ready.push(f.key);
        } else {
            next_pending.insert(f.key.path.clone(), f.key);
        }
    }
    *pending = next_pending;
    ready
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_template_fills_placeholders() {
        let path = Path::new("C:/Klipler/CS2/maç 1.mp4");
        // 2027-01-01
        assert_eq!(render_title("{folder} · {name} ({date})", path, 1_798_761_600), "CS2 · maç 1 (2027-01-01)");
        assert_eq!(render_title("  ", path, 0), "maç 1");
    }

    fn found(path: &str, size: u64, locked: bool) -> Found {
        Found { key: FileKey { path: path.into(), size, modified: 1 }, locked }
    }

    #[test]
    fn video_extensions() {
        assert!(is_video(Path::new("a/b.MP4")));
        assert!(is_video(Path::new("clip.mkv")));
        assert!(!is_video(Path::new("notes.txt")));
        assert!(!is_video(Path::new("noext")));
    }

    #[test]
    fn scan_steps_snap_and_read_well() {
        assert_eq!(SCAN_STEPS[0], 15);
        assert_eq!(scan_step_index(15), 0);
        assert_eq!(scan_step_index(86400), SCAN_STEPS.iter().position(|s| *s == 86400).unwrap());
        assert_eq!(scan_step_index(20), 0);
        assert_eq!(scan_step_index(u64::MAX), SCAN_STEPS.len() - 1);
        // The language is process-wide and other tests may set it.
        let l = crate::i18n::l;
        assert_eq!(interval_label(15), format!("15 {}", l("sn", "s")));
        assert_eq!(interval_label(300), format!("5 {}", l("dk", "min")));
        assert_eq!(interval_label(3600), format!("1 {}", l("saat", "hour")));
        assert_eq!(interval_label(3 * 3600), format!("3 {}", l("saat", "hours")));
        assert_eq!(interval_label(86400), format!("1 {}", l("gün", "day")));
    }

    #[test]
    fn new_file_needs_two_stable_scans() {
        let seen = HashSet::new();
        let mut pending = HashMap::new();
        assert!(ready(vec![found("a.mp4", 10, false)], &seen, &mut pending).is_empty());
        let r = ready(vec![found("a.mp4", 10, false)], &seen, &mut pending);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].path, PathBuf::from("a.mp4"));
    }

    #[test]
    fn growing_or_locked_file_waits() {
        let seen = HashSet::new();
        let mut pending = HashMap::new();
        ready(vec![found("rec.mp4", 10, true)], &seen, &mut pending);
        // Still growing.
        assert!(ready(vec![found("rec.mp4", 20, false)], &seen, &mut pending).is_empty());
        // Same size, but still open by the recorder.
        assert!(ready(vec![found("rec.mp4", 20, true)], &seen, &mut pending).is_empty());
        // Closed and unchanged.
        assert_eq!(ready(vec![found("rec.mp4", 20, false)], &seen, &mut pending).len(), 1);
    }

    #[test]
    fn seen_and_empty_files_are_skipped() {
        let mut seen = HashSet::new();
        seen.insert(found("old.mp4", 5, false).key);
        let mut pending = HashMap::new();
        for _ in 0..2 {
            assert!(
                ready(
                    vec![found("old.mp4", 5, false), found("empty.mp4", 0, false)],
                    &seen,
                    &mut pending
                )
                .is_empty()
            );
        }
    }

    #[test]
    fn deleted_file_drops_out_of_pending() {
        let seen = HashSet::new();
        let mut pending = HashMap::new();
        ready(vec![found("a.mp4", 10, false)], &seen, &mut pending);
        ready(vec![], &seen, &mut pending);
        assert!(pending.is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn scan_sees_open_file_as_locked() {
        let dir = std::env::temp_dir().join(format!("uplech-scan-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let video = dir.join("rec.mp4");
        std::fs::write(&video, b"data").unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();

        let writer = std::fs::OpenOptions::new().append(true).open(&video).unwrap();
        let found = scan(&dir).unwrap();
        assert_eq!(found.len(), 1, "only the video is listed");
        assert!(found[0].locked, "open by a writer");
        drop(writer);
        assert!(!scan(&dir).unwrap()[0].locked);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
