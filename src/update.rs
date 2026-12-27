//! Updates and release notes. Both come from the GitHub releases of [`REPO`]:
//! a version's notes are its release body.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::PathBuf;

pub const REPO: &str = "lechixy/Uplech";
pub const REPO_URL: &str = "https://github.com/lechixy/Uplech";
pub const RELEASES_URL: &str = "https://github.com/lechixy/Uplech/releases";
pub const PRIVACY_URL_EN: &str = "https://github.com/lechixy/Uplech/blob/main/PRIVACY.md";
pub const PRIVACY_URL_TR: &str = "https://github.com/lechixy/Uplech/blob/main/PRIVACY.tr.md";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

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

/// A published GitHub release.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub body: String,
    pub date: Option<String>,
    pub page: String,
    /// The .msix asset, when the release has one.
    pub msix: Option<String>,
}

impl Release {
    /// The notes in the app's language. A release body may hold both, each
    /// after its own `<!-- tr -->` or `<!-- en -->` line (invisible on GitHub);
    /// a body without them is shown whole.
    pub fn notes(&self) -> &str {
        section(&self.body, if crate::i18n::english() { "<!-- en -->" } else { "<!-- tr -->" })
    }
}

fn section<'a>(body: &'a str, marker: &str) -> &'a str {
    let Some((_, rest)) = body.split_once(marker) else {
        return body.trim();
    };
    let end = ["<!-- tr -->", "<!-- en -->"].iter().filter_map(|m| rest.find(m)).min().unwrap_or(rest.len());
    rest[..end].trim().trim_end_matches("---").trim()
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    body: Option<String>,
    html_url: String,
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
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
        .user_agent(concat!("uplech/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(20))
        .build()?)
}

/// Asks GitHub for the published releases, newest version first. Empty when
/// there is none yet.
pub fn releases() -> Result<Vec<Release>> {
    let resp = client()?.get(format!("https://api.github.com/repos/{REPO}/releases?per_page=30")).send()?;
    Ok(from_api(resp.error_for_status()?.json()?))
}

/// Drops drafts, pre-releases and tags that are not versions; sorts the rest.
fn from_api(list: Vec<ApiRelease>) -> Vec<Release> {
    let mut out: Vec<Release> = list
        .into_iter()
        .filter(|r| !r.draft && !r.prerelease && parse_version(&r.tag_name).is_some())
        .map(|r| Release {
            version: r.tag_name.trim_start_matches('v').to_owned(),
            body: r.body.unwrap_or_default().trim().to_owned(),
            date: r.published_at.map(|d| d.chars().take(10).collect()),
            page: r.html_url,
            msix: r.assets.into_iter().find(|a| a.name.to_ascii_lowercase().ends_with(".msix")).map(|a| a.browser_download_url),
        })
        .collect();
    out.sort_by_key(|r| std::cmp::Reverse(parse_version(&r.version)));
    out
}

/// Downloads the release's MSIX to the temp folder; opening it starts App Installer.
pub fn download(release: &Release) -> Result<PathBuf> {
    let url = release.msix.as_deref().context("no .msix in this release")?;
    let bytes = client()?.get(url).timeout(std::time::Duration::from_secs(600)).send()?.error_for_status()?.bytes()?;
    let path = std::env::temp_dir().join(format!("Uplech_{}_x64.msix", release.version));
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
    fn releases_are_filtered_and_sorted() {
        let json = r#"[
            {"tag_name":"v1.0.0","body":" first ","html_url":"p1","published_at":"2026-12-28T10:00:00Z"},
            {"tag_name":"v1.10.0","body":null,"html_url":"p3","published_at":null,
             "assets":[{"name":"Uplech.cer","browser_download_url":"c"},{"name":"Uplech_1.10.0.0_x64.msix","browser_download_url":"m"}]},
            {"tag_name":"v1.2.0","html_url":"p2","published_at":null},
            {"tag_name":"v2.0.0","html_url":"d","published_at":null,"draft":true},
            {"tag_name":"v2.0.0-beta","html_url":"b","published_at":null,"prerelease":true},
            {"tag_name":"nightly","html_url":"n","published_at":null}
        ]"#;
        let releases = from_api(serde_json::from_str(json).unwrap());
        let versions: Vec<_> = releases.iter().map(|r| r.version.as_str()).collect();
        assert_eq!(versions, ["1.10.0", "1.2.0", "1.0.0"]);
        assert_eq!(releases[0].msix.as_deref(), Some("m"));
        assert_eq!((releases[2].body.as_str(), releases[2].date.as_deref()), ("first", Some("2026-12-28")));
    }

    #[test]
    fn notes_pick_the_language_section() {
        let both = "<!-- tr -->\n- bir\n\n---\n\n<!-- en -->\n- one\n";
        assert_eq!(section(both, "<!-- tr -->"), "- bir");
        assert_eq!(section(both, "<!-- en -->"), "- one");
        assert_eq!(section("- only\n", "<!-- tr -->"), "- only");
    }
}
