//! Video details beyond title/description/visibility: categories, schedule
//! times, title rules, and the calls made after the upload itself
//! (custom thumbnail, playlist, captions).

use crate::i18n::l;
use crate::upload::VideoMeta;
use anyhow::{Context, Result, bail};
use reqwest::blocking::Client;
use serde_json::json;
use std::path::Path;

/// YouTube's assignable categories in most regions (videoCategories.list).
pub const CATEGORIES: &[(&str, &str, &str)] = &[
    ("1", "Film ve Animasyon", "Film & Animation"),
    ("2", "Otomobiller ve Araçlar", "Autos & Vehicles"),
    ("10", "Müzik", "Music"),
    ("15", "Evcil Hayvanlar", "Pets & Animals"),
    ("17", "Spor", "Sports"),
    ("19", "Seyahat ve Etkinlikler", "Travel & Events"),
    ("20", "Oyun", "Gaming"),
    ("22", "Kişiler ve Bloglar", "People & Blogs"),
    ("23", "Komedi", "Comedy"),
    ("24", "Eğlence", "Entertainment"),
    ("25", "Haberler ve Politika", "News & Politics"),
    ("26", "Nasıl Yapılır ve Stil", "Howto & Style"),
    ("27", "Eğitim", "Education"),
    ("28", "Bilim ve Teknoloji", "Science & Technology"),
    ("29", "Kâr Amacı Gütmeyen Kuruluşlar", "Nonprofits & Activism"),
];

pub const DEFAULT_CATEGORY: &str = "22";

/// YouTube rejects titles over 100 characters and titles containing < or >.
pub fn clean_title(title: &str) -> String {
    let title: String = title.chars().filter(|c| *c != '<' && *c != '>').collect();
    let title = title.trim();
    let title = if title.is_empty() { "Video" } else { title };
    title.chars().take(100).collect()
}

/// "a, b ,, c" → ["a", "b", "c"]. YouTube allows 500 characters of tags in total.
pub fn parse_tags(text: &str) -> Vec<String> {
    let mut total = 0;
    text.split(',')
        .map(|t| t.trim().replace(['<', '>'], ""))
        .filter(|t| !t.is_empty())
        .take_while(|t| {
            total += t.chars().count() + 1;
            total <= 500
        })
        .collect()
}

/// Parses "YYYY-MM-DD HH:MM" in local time into an RFC 3339 UTC time for
/// `status.publishAt`. Empty text means "not scheduled".
pub fn parse_schedule(text: &str, now_unix: u64) -> Result<Option<String>> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let bad = || anyhow::anyhow!("{}", l("Yayın zamanı YYYY-AA-GG SS:DD biçiminde olmalı", "Publish time must look like YYYY-MM-DD HH:MM"));
    let (date, time) = text.split_once([' ', 'T']).ok_or_else(bad)?;
    let mut d = date.split('-').map(|p| p.parse::<u32>());
    let mut t = time.split(':').map(|p| p.parse::<u32>());
    let (Some(Ok(year)), Some(Ok(month)), Some(Ok(day)), None) = (d.next(), d.next(), d.next(), d.next()) else {
        return Err(bad());
    };
    let (Some(Ok(hour)), Some(Ok(minute)), None) = (t.next(), t.next(), t.next()) else {
        return Err(bad());
    };
    if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) || hour > 23 || minute > 59 {
        return Err(bad());
    }
    let utc = local_to_unix(year, month, day, hour, minute)?;
    if utc <= now_unix + 60 {
        bail!("{}", l("Yayın zamanı gelecekte olmalı", "The publish time must be in the future"));
    }
    Ok(Some(format_rfc3339(utc)))
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days since 1970-01-01 (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (i64::from(m) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

pub fn format_rfc3339(unix: u64) -> String {
    let (y, m, d) = civil_from_days((unix / 86400) as i64);
    let s = unix % 86400;
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s % 3600 / 60, s % 60)
}

#[cfg(windows)]
fn local_to_unix(year: u32, month: u32, day: u32, hour: u32, minute: u32) -> Result<u64> {
    use windows::Win32::Foundation::SYSTEMTIME;
    use windows::Win32::System::Time::TzSpecificLocalTimeToSystemTime;
    let local = SYSTEMTIME {
        wYear: year as u16,
        wMonth: month as u16,
        wDay: day as u16,
        wHour: hour as u16,
        wMinute: minute as u16,
        ..Default::default()
    };
    let mut utc = SYSTEMTIME::default();
    unsafe { TzSpecificLocalTimeToSystemTime(None, &local, &mut utc)? };
    let days = days_from_civil(i64::from(utc.wYear), u32::from(utc.wMonth), u32::from(utc.wDay));
    Ok((days * 86400) as u64 + u64::from(utc.wHour) * 3600 + u64::from(utc.wMinute) * 60)
}

#[cfg(not(windows))]
fn local_to_unix(year: u32, month: u32, day: u32, hour: u32, minute: u32) -> Result<u64> {
    let days = days_from_civil(i64::from(year), month, day);
    Ok((days * 86400) as u64 + u64::from(hour) * 3600 + u64::from(minute) * 60)
}

/// Shows a stored RFC 3339 UTC time in local time, "YYYY-MM-DD HH:MM".
#[cfg(windows)]
pub fn display_local(rfc3339: &str) -> String {
    use windows::Win32::Foundation::SYSTEMTIME;
    use windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime;
    let parse = |r: std::ops::Range<usize>| rfc3339.get(r).and_then(|s| s.parse::<u16>().ok());
    let (Some(y), Some(mo), Some(d), Some(h), Some(mi)) = (parse(0..4), parse(5..7), parse(8..10), parse(11..13), parse(14..16)) else {
        return rfc3339.to_owned();
    };
    let utc = SYSTEMTIME { wYear: y, wMonth: mo, wDay: d, wHour: h, wMinute: mi, ..Default::default() };
    let mut local = SYSTEMTIME::default();
    if unsafe { SystemTimeToTzSpecificLocalTime(None, &utc, &mut local) }.is_err() {
        return rfc3339.to_owned();
    }
    format!("{:04}-{:02}-{:02} {:02}:{:02}", local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute)
}

#[cfg(not(windows))]
pub fn display_local(rfc3339: &str) -> String {
    rfc3339.replace('T', " ").trim_end_matches(":00Z").to_owned()
}

/// A Unix time as local date and time: "21 Ara 2026 21:28" or "Dec 21, 2026, 21:28".
pub fn display_date_time(unix: u64) -> String {
    const TR: [&str; 12] = ["Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara"];
    const EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    // "YYYY-MM-DD HH:MM" in local time.
    let local = display_local(&format_rfc3339(unix));
    let parse = |r: std::ops::Range<usize>| local.get(r).and_then(|s| s.parse::<usize>().ok());
    let (Some(y), Some(m @ 1..=12), Some(d), Some(time)) = (parse(0..4), parse(5..7), parse(8..10), local.get(11..16)) else {
        return local;
    };
    if crate::i18n::english() {
        format!("{} {d}, {y}, {time}", EN[m - 1])
    } else {
        format!("{d} {} {y} {time}", TR[m - 1])
    }
}

/// How long ago, in the largest whole unit: "az önce", "3 gün önce", "1 week ago".
pub fn relative_time(seconds_ago: u64) -> String {
    use crate::i18n::l;
    const UNITS: [(u64, &str, &str, &str); 6] = [
        (31_536_000, "yıl", "year", "years"),
        (2_592_000, "ay", "month", "months"),
        (604_800, "hafta", "week", "weeks"),
        (86_400, "gün", "day", "days"),
        (3_600, "saat", "hour", "hours"),
        (60, "dakika", "minute", "minutes"),
    ];
    for (size, tr, en, en_many) in UNITS {
        let n = seconds_ago / size;
        if n >= 1 {
            return if crate::i18n::english() {
                format!("{n} {} ago", if n == 1 { en } else { en_many })
            } else {
                format!("{n} {tr} önce")
            };
        }
    }
    l("az önce", "just now").to_owned()
}

// ---- Calls made after the upload ----

const API: &str = "https://www.googleapis.com/youtube/v3";
const UPLOAD_API: &str = "https://www.googleapis.com/upload/youtube/v3";
/// thumbnails.set rejects larger files.
const MAX_THUMBNAIL_BYTES: u64 = 2 * 1024 * 1024;

pub fn has_extras(meta: &VideoMeta) -> bool {
    meta.thumbnail.is_some() || meta.playlist_id.is_some() || meta.captions.is_some()
}

/// Runs the custom thumbnail, playlist and caption steps; each failure is
/// reported in the returned line, the others still run.
pub fn apply(access_token: &str, video_id: &str, meta: &VideoMeta) -> String {
    let client = Client::new();
    let mut notes = Vec::new();
    let mut step = |ok: &str, result: Result<()>| match result {
        Ok(()) => notes.push(ok.to_owned()),
        Err(e) => notes.push(format!("{e:#}")),
    };
    if let Some(path) = &meta.thumbnail {
        step(l("Küçük resim ayarlandı", "Thumbnail set"), set_thumbnail(&client, access_token, video_id, path));
    }
    if let Some(playlist) = &meta.playlist_id {
        step(l("Oynatma listesine eklendi", "Added to the playlist"), add_to_playlist(&client, access_token, video_id, playlist));
    }
    if let Some(path) = &meta.captions {
        step(
            l("Altyazı yüklendi", "Captions uploaded"),
            upload_captions(&client, access_token, video_id, path, &meta.caption_language),
        );
    }
    notes.join(" · ")
}

fn check(resp: reqwest::blocking::Response, what: &str) -> Result<reqwest::blocking::Response> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let body = resp.text().unwrap_or_default();
    // Google's error JSON: {"error": {"message": "..."}}
    let message = serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(str::to_owned))
        .unwrap_or(body);
    bail!("{what} ({status}): {message}")
}

fn set_thumbnail(client: &Client, token: &str, video_id: &str, path: &Path) -> Result<()> {
    let what = l("Küçük resim ayarlanamadı", "Could not set the thumbnail");
    let bytes = std::fs::read(path).with_context(|| format!("{what}: {}", path.display()))?;
    if bytes.len() as u64 > MAX_THUMBNAIL_BYTES {
        bail!("{what}: {}", l("dosya 2 MB'tan büyük", "the file is larger than 2 MB"));
    }
    let mime = match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("png") => "image/png",
        _ => "image/jpeg",
    };
    let resp = client
        .post(format!("{UPLOAD_API}/thumbnails/set"))
        .query(&[("videoId", video_id), ("uploadType", "media")])
        .bearer_auth(token)
        .header(reqwest::header::CONTENT_TYPE, mime)
        .body(bytes)
        .send()?;
    check(resp, what).map(|_| ())
}

fn add_to_playlist(client: &Client, token: &str, video_id: &str, playlist_id: &str) -> Result<()> {
    let resp = client
        .post(format!("{API}/playlistItems"))
        .query(&[("part", "snippet")])
        .bearer_auth(token)
        .json(&json!({
            "snippet": {
                "playlistId": playlist_id,
                "resourceId": { "kind": "youtube#video", "videoId": video_id },
            }
        }))
        .send()?;
    check(resp, l("Oynatma listesine eklenemedi", "Could not add to the playlist")).map(|_| ())
}

fn upload_captions(client: &Client, token: &str, video_id: &str, path: &Path, language: &str) -> Result<()> {
    let what = l("Altyazı yüklenemedi", "Could not upload the captions");
    let file = std::fs::read(path).with_context(|| format!("{what}: {}", path.display()))?;
    let language = if language.trim().is_empty() { "tr" } else { language.trim() };
    let metadata = json!({ "snippet": { "videoId": video_id, "language": language, "name": "" } });
    // multipart/related: JSON metadata, then the caption file.
    let boundary = "uplech-caption-boundary";
    let mut body = format!(
        "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{metadata}\r\n--{boundary}\r\nContent-Type: application/octet-stream\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(&file);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let resp = client
        .post(format!("{UPLOAD_API}/captions"))
        .query(&[("part", "snippet"), ("uploadType", "multipart")])
        .bearer_auth(token)
        .header(reqwest::header::CONTENT_TYPE, format!("multipart/related; boundary={boundary}"))
        .body(body)
        .send()?;
    check(resp, what).map(|_| ())
}

/// The signed-in channel's playlists as (id, title), all pages.
pub fn list_playlists(token: &str) -> Result<Vec<(String, String)>> {
    let client = Client::new();
    let mut out = Vec::new();
    let mut page: Option<String> = None;
    loop {
        let mut query = vec![("part", "snippet"), ("mine", "true"), ("maxResults", "50")];
        if let Some(p) = &page {
            query.push(("pageToken", p.as_str()));
        }
        let resp = client.get(format!("{API}/playlists")).query(&query).bearer_auth(token).send()?;
        let json: serde_json::Value = check(resp, l("Oynatma listeleri alınamadı", "Could not get the playlists"))?.json()?;
        for item in json["items"].as_array().into_iter().flatten() {
            if let (Some(id), Some(title)) = (item["id"].as_str(), item["snippet"]["title"].as_str()) {
                out.push((id.to_owned(), title.to_owned()));
            }
        }
        match json["nextPageToken"].as_str() {
            Some(next) => page = Some(next.to_owned()),
            None => return Ok(out),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_time_picks_the_largest_unit() {
        let english = crate::i18n::english();
        let check = |secs, tr: &str, en: &str| assert_eq!(relative_time(secs), if english { en } else { tr });
        check(5, "az önce", "just now");
        check(60, "1 dakika önce", "1 minute ago");
        check(2 * 3600 + 59, "2 saat önce", "2 hours ago");
        check(86_400 * 6, "6 gün önce", "6 days ago");
        check(86_400 * 8, "1 hafta önce", "1 week ago");
        check(86_400 * 40, "1 ay önce", "1 month ago");
        check(31_536_000 * 2, "2 yıl önce", "2 years ago");
    }

    #[test]
    fn titles_are_cleaned_and_cut() {
        assert_eq!(clean_title("  a <b> c "), "a b c");
        assert_eq!(clean_title("<>"), "Video");
        assert_eq!(clean_title(&"ş".repeat(150)).chars().count(), 100);
    }

    #[test]
    fn tags_split_on_commas() {
        assert_eq!(parse_tags(" oyun, cs2 ,, <x> "), vec!["oyun", "cs2", "x"]);
        assert!(parse_tags("").is_empty());
        assert!(parse_tags(&"a".repeat(600)).is_empty());
    }

    #[test]
    fn dates_round_trip() {
        for days in [-1, 0, 59, 365 * 30 + 7, 20_000] {
            let (y, m, d) = civil_from_days(days);
            assert_eq!(days_from_civil(y, m, d), days);
        }
        assert_eq!(format_rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_rfc3339(1_798_761_600), "2027-01-01T00:00:00Z");
    }

    #[test]
    fn schedule_rejects_bad_and_past_times() {
        let now = 1_798_761_600; // 2027-01-01 UTC
        assert_eq!(parse_schedule(" ", now).unwrap(), None);
        assert!(parse_schedule("2027-02-30 10:00", now).is_err());
        assert!(parse_schedule("2027-01-05 24:00", now).is_err());
        assert!(parse_schedule("yarın", now).is_err());
        assert!(parse_schedule("2020-01-01 10:00", now).is_err());
        let at = parse_schedule("2027-03-10 18:30", now).unwrap().unwrap();
        assert!(at.starts_with("2027-03-10T") && at.ends_with(":30:00Z"), "{at}");
    }
}
