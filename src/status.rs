//! Post-upload processing status via videos.list (part=snippet,status,processingDetails).
//! YouTube generates thumbnails during processing; processingDetails.thumbnailsAvailability
//! turns "available" once they exist, usually well before processing succeeds.
//! processingDetails is owner-only and needs the youtube.readonly scope.
//! https://developers.google.com/youtube/v3/docs/videos#processingDetails

use anyhow::{Result, anyhow, bail};
use serde::Deserialize;

const LIST_URL: &str = "https://www.googleapis.com/youtube/v3/videos";

#[derive(Deserialize)]
struct ListResponse {
    #[serde(default)]
    items: Vec<Video>,
}

#[derive(Deserialize)]
struct Video {
    snippet: Option<Snippet>,
    status: Option<Status>,
    #[serde(rename = "processingDetails")]
    processing: Option<ProcessingDetails>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    upload_status: Option<String>,
    failure_reason: Option<String>,
    rejection_reason: Option<String>,
}

#[derive(Deserialize)]
struct Snippet {
    #[serde(default)]
    thumbnails: std::collections::HashMap<String, Thumbnail>,
}

#[derive(Deserialize)]
struct Thumbnail {
    url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProcessingDetails {
    thumbnails_availability: Option<String>,
    processing_status: Option<String>,
    processing_progress: Option<ProcessingProgress>,
    processing_failure_reason: Option<String>,
}

/// The API returns these numbers as strings.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProcessingProgress {
    parts_total: Option<String>,
    parts_processed: Option<String>,
    time_left_ms: Option<String>,
}

pub enum Phase {
    /// Still processing; percent/ETA are YouTube's estimates and may be absent.
    Processing {
        percent: Option<f32>,
        time_left_secs: Option<u64>,
    },
    Succeeded,
    Failed(String),
}

/// The phase plus the thumbnail URL once YouTube reports thumbnails as available.
pub fn fetch(access_token: &str, video_id: &str) -> Result<(Phase, Option<String>)> {
    let resp = reqwest::blocking::Client::new()
        .get(LIST_URL)
        .bearer_auth(access_token)
        .query(&[("part", "snippet,status,processingDetails"), ("id", video_id)])
        .send()?;
    let code = resp.status();
    let body = resp.text()?;
    if !code.is_success() {
        bail!("{}", t!("durum sorgusu başarısız ({code}): {body}", "status request failed ({code}): {body}"));
    }
    let list: ListResponse = serde_json::from_str(&body)?;
    let video = list
        .items
        .into_iter()
        .next()
        .ok_or_else(|| anyhow!("{}", crate::i18n::l("video bulunamadı (silinmiş olabilir)", "video not found (it may have been deleted)")))?;
    let thumbnail = thumbnail_of(&video);
    Ok((phase_of(video), thumbnail))
}

/// Prefers the 320x180 "medium" image, the size the queue row shows.
fn thumbnail_of(video: &Video) -> Option<String> {
    let available = video
        .processing
        .as_ref()
        .and_then(|p| p.thumbnails_availability.as_deref())
        == Some("available");
    let thumbs = &video.snippet.as_ref()?.thumbnails;
    available
        .then(|| ["medium", "high", "default"].iter().find_map(|k| thumbs.get(*k)))
        .flatten()
        .map(|t| t.url.clone())
}

fn phase_of(video: Video) -> Phase {
    if let Some(status) = &video.status {
        match status.upload_status.as_deref() {
            Some("failed") => {
                return Phase::Failed(t!(
                    "yükleme başarısız: {}",
                    "upload failed: {}",
                    upload_failure_text(status.failure_reason.as_deref())
                ));
            }
            Some("rejected") => {
                return Phase::Failed(t!(
                    "YouTube videoyu reddetti: {}",
                    "YouTube rejected the video: {}",
                    rejection_text(status.rejection_reason.as_deref())
                ));
            }
            Some("deleted") => return Phase::Failed(crate::i18n::l("video silindi", "video deleted").into()),
            _ => {}
        }
    }

    let Some(processing) = video.processing else {
        // Details not ready yet right after upload.
        return Phase::Processing { percent: None, time_left_secs: None };
    };
    match processing.processing_status.as_deref() {
        Some("succeeded") => Phase::Succeeded,
        Some("failed") => Phase::Failed(t!(
            "işleme başarısız: {}",
            "processing failed: {}",
            processing_failure_text(processing.processing_failure_reason.as_deref())
        )),
        Some("terminated") => Phase::Failed(crate::i18n::l("işleme YouTube tarafından durduruldu", "YouTube stopped processing").into()),
        _ => {
            let progress = processing.processing_progress;
            let num = |s: Option<&String>| s.and_then(|v| v.parse::<f64>().ok());
            let percent = progress.as_ref().and_then(|p| {
                let total = num(p.parts_total.as_ref())?;
                let done = num(p.parts_processed.as_ref())?;
                (total > 0.0).then(|| (100.0 * done / total) as f32)
            });
            let time_left_secs = progress
                .as_ref()
                .and_then(|p| num(p.time_left_ms.as_ref()))
                .map(|ms| (ms / 1000.0) as u64);
            Phase::Processing { percent, time_left_secs }
        }
    }
}

fn upload_failure_text(reason: Option<&str>) -> String {
    match reason {
        Some("conversion") => crate::i18n::l("video dönüştürülemedi", "video could not be converted").into(),
        Some("invalidFile") => crate::i18n::l("geçersiz dosya", "invalid file").into(),
        Some("emptyFile") => crate::i18n::l("dosya boş", "file is empty").into(),
        Some("tooSmall") => crate::i18n::l("dosya çok küçük", "file is too small").into(),
        Some("codec") => crate::i18n::l("codec desteklenmiyor", "codec not supported").into(),
        Some("uploadAborted") => crate::i18n::l("yükleme yarıda kesildi", "upload was aborted").into(),
        Some(other) => other.into(),
        None => crate::i18n::l("bilinmeyen neden", "unknown reason").into(),
    }
}

fn rejection_text(reason: Option<&str>) -> String {
    match reason {
        Some("copyright") => crate::i18n::l("telif hakkı", "copyright").into(),
        Some("inappropriate") => crate::i18n::l("uygunsuz içerik", "inappropriate content").into(),
        Some("duplicate") => crate::i18n::l("aynı video zaten var", "duplicate video").into(),
        Some("termsOfUse") => crate::i18n::l("kullanım koşulları ihlali", "terms of use violation").into(),
        Some("uploaderAccountSuspended") => crate::i18n::l("hesap askıya alınmış", "account suspended").into(),
        Some("length") => crate::i18n::l("video süresi sınırı aşıyor", "video is too long").into(),
        Some("claim") => "hak talebi".into(),
        Some("uploaderAccountClosed") => crate::i18n::l("hesap kapatılmış", "account closed").into(),
        Some("trademark") => "marka ihlali".into(),
        Some("legal") => "hukuki neden".into(),
        Some(other) => other.into(),
        None => "neden belirtilmedi".into(),
    }
}

fn processing_failure_text(reason: Option<&str>) -> String {
    match reason {
        Some("uploadFailed") => crate::i18n::l("yükleme hatalı", "upload failed").into(),
        Some("transcodeFailed") => crate::i18n::l("dönüştürme (transcode) başarısız", "transcoding failed").into(),
        Some("streamingFailed") => crate::i18n::l("yayın hazırlığı başarısız", "streaming setup failed").into(),
        Some(other) => other.into(),
        None => crate::i18n::l("bilinmeyen neden", "unknown reason").into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phase(json: &str) -> Phase {
        phase_of(serde_json::from_str(json).unwrap())
    }

    #[test]
    fn processing_with_progress() {
        let p = phase(
            r#"{"status":{"uploadStatus":"uploaded"},
                "processingDetails":{"processingStatus":"processing",
                "processingProgress":{"partsTotal":"200","partsProcessed":"50","timeLeftMs":"90000"}}}"#,
        );
        let Phase::Processing { percent, time_left_secs } = p else { panic!("not processing") };
        assert_eq!(percent, Some(25.0));
        assert_eq!(time_left_secs, Some(90));
    }

    #[test]
    fn missing_details_means_still_processing() {
        assert!(matches!(
            phase(r#"{"status":{"uploadStatus":"uploaded"}}"#),
            Phase::Processing { percent: None, time_left_secs: None }
        ));
    }

    #[test]
    fn succeeded() {
        assert!(matches!(
            phase(r#"{"status":{"uploadStatus":"processed"},"processingDetails":{"processingStatus":"succeeded"}}"#),
            Phase::Succeeded
        ));
    }

    #[test]
    fn rejected_beats_processing() {
        let Phase::Failed(msg) = phase(
            r#"{"status":{"uploadStatus":"rejected","rejectionReason":"duplicate"},
                "processingDetails":{"processingStatus":"processing"}}"#,
        ) else { panic!("not failed") };
        assert!(msg.contains("aynı video"));
    }

    #[test]
    fn processing_failed() {
        let Phase::Failed(msg) = phase(
            r#"{"processingDetails":{"processingStatus":"failed","processingFailureReason":"transcodeFailed"}}"#,
        ) else { panic!("not failed") };
        assert!(msg.contains("transcode"));
    }

    #[test]
    fn zero_parts_total_has_no_percent() {
        let Phase::Processing { percent, .. } = phase(
            r#"{"processingDetails":{"processingStatus":"processing",
                "processingProgress":{"partsTotal":"0","partsProcessed":"0"}}}"#,
        ) else { panic!("not processing") };
        assert_eq!(percent, None);
    }

    #[test]
    fn thumbnail_only_once_available() {
        let json = |avail: &str| {
            format!(
                r#"{{"snippet":{{"thumbnails":{{"default":{{"url":"d"}},"medium":{{"url":"m"}}}}}},
                    "processingDetails":{{"processingStatus":"processing","thumbnailsAvailability":"{avail}"}}}}"#
            )
        };
        let video: Video = serde_json::from_str(&json("inProgress")).unwrap();
        assert_eq!(thumbnail_of(&video), None);
        let video: Video = serde_json::from_str(&json("available")).unwrap();
        assert_eq!(thumbnail_of(&video).as_deref(), Some("m"));
    }
}
