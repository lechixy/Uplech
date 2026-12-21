//! Updates and release notes. New versions are GitHub releases of
//! [`REPO`]; their notes are the release body. The notes of the running
//! version and older ones come from CHANGELOG.md, built into the exe.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::PathBuf;

pub const REPO: &str = "lechixy/yt-uploader";
pub const REPO_URL: &str = "https://github.com/lechixy/yt-uploader";
pub const RELEASES_URL: &str = "https://github.com/lechixy/yt-uploader/releases";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

const CHANGELOG_EN: &str = include_str!("../CHANGELOG.md");
const CHANGELOG_TR: &str = include_str!("../CHANGELOG.tr.md");

/// One version's notes: "## 0.3.0 — 2026-12-21" followed by markdown lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Notes {
    pub version: String,
    pub date: Option<String>,
    pub body: String,
}

/// CHANGELOG.md (or CHANGELOG.tr.md in Turkish), newest first.
pub fn changelog() -> Vec<Notes> {
    parse_changelog(if crate::i18n::english() { CHANGELOG_EN } else { CHANGELOG_TR })
}

fn parse_changelog(text: &str) -> Vec<Notes> {
    let mut out: Vec<Notes> = Vec::new();
    for line in text.lines() {
        if let Some(head) = line.strip_prefix("## ") {
            let (version, date) = match head.split_once(['—', '-']) {
                Some((v, d)) if parse_version(v.trim()).is_some() => (v.trim(), Some(d.trim().to_owned())),
                _ => (head.trim(), None),
            };
            out.push(Notes { version: version.trim_start_matches('v').to_owned(), date, body: String::new() });
        } else if let Some(notes) = out.last_mut() {
            notes.body.push_str(line);
            notes.body.push('\n');
        }
    }
    for notes in &mut out {
        notes.body = notes.body.trim().to_owned();
    }
    out
}

/// "v1.2.3" / "1.2.3" → (1, 2, 3). Pre-release suffixes are ignored.
pub fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let text = text.trim().trim_start_matches('v');
    let core = text.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
    Some((parts.next()??, parts.next().flatten().unwrap_or(0), parts.next().flatten().unwrap_or(0)))
}

pub fn is_newer(candidate: &str, than: &str) -> bool {
    matches!((parse_version(candidate), parse_version(than)), (Some(a), Some(b)) if a > b)
}

/// The latest GitHub release.
#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub body: String,
    pub date: Option<String>,
    pub page: String,
    /// The .msix asset, when the release has one.
    pub msix: Option<String>,
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    body: Option<String>,
    html_url: String,
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
}

fn client() -> Result<reqwest::blocking::Client> {
    Ok(reqwest::blocking::Client::builder()
        .user_agent(concat!("yt-uploader/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(20))
        .build()?)
}

/// Asks GitHub for the latest release. Ok(None): there is none yet.
pub fn latest() -> Result<Option<Release>> {
    let resp = client()?.get(format!("https://api.github.com/repos/{REPO}/releases/latest")).send()?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let r: ApiRelease = resp.error_for_status()?.json()?;
    let version = r.tag_name.trim_start_matches('v').to_owned();
    Ok(Some(Release {
        version,
        body: r.body.unwrap_or_default().trim().to_owned(),
        date: r.published_at.map(|d| d.chars().take(10).collect()),
        page: r.html_url,
        msix: r.assets.into_iter().find(|a| a.name.to_ascii_lowercase().ends_with(".msix")).map(|a| a.browser_download_url),
    }))
}

/// Downloads the release's MSIX to the temp folder; opening it starts App Installer.
pub fn download(release: &Release) -> Result<PathBuf> {
    let url = release.msix.as_deref().context("no .msix in this release")?;
    let bytes = client()?.get(url).timeout(std::time::Duration::from_secs(600)).send()?.error_for_status()?.bytes()?;
    let path = std::env::temp_dir().join(format!("YtUploader_{}_x64.msix", release.version));
    std::fs::write(&path, &bytes)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_numerically() {
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(is_newer("1.0", "0.9.0"));
        assert!(!is_newer("0.3.0", "0.3.0"));
        assert!(!is_newer("0.2.9-beta", "0.3.0"));
        assert!(!is_newer("garbage", "0.1.0"));
    }

    #[test]
    fn changelog_parses_sections() {
        let notes = parse_changelog("# Title\n\n## 0.2.0 — 2026-12-20\n- a\n- b\n\n## v0.1.0\ntext\n");
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0], Notes { version: "0.2.0".into(), date: Some("2026-12-20".into()), body: "- a\n- b".into() });
        assert_eq!(notes[1].version, "0.1.0");
        assert_eq!(notes[1].date, None);
    }

    #[test]
    fn built_in_changelogs_have_the_current_version() {
        for text in [CHANGELOG_EN, CHANGELOG_TR] {
            assert!(parse_changelog(text).iter().any(|n| n.version == CURRENT), "changelog needs a ## {CURRENT} section");
        }
    }
}
