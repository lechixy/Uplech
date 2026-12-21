//! Thumbnails shown in the queue.
//!
//! A job first shows the thumbnail Windows Explorer has for the local video
//! file (made at enqueue time, before an after-upload action can delete the
//! file). Once YouTube has made its own thumbnail it replaces the local one.
//! YouTube's are saved as `<video id>.jpg`, local ones as `local-<job id>.png`.

use anyhow::Result;
use std::path::{Path, PathBuf};

pub fn local_path(dir: &Path, job_id: u64) -> PathBuf {
    dir.join(format!("local-{job_id}.png"))
}

pub fn youtube_path(dir: &Path, video_id: &str) -> PathBuf {
    dir.join(format!("{video_id}.jpg"))
}

/// True when `path` is YouTube's thumbnail for this video and still exists.
pub fn is_youtube(path: Option<&PathBuf>, video_id: &str) -> bool {
    path.is_some_and(|p| {
        p.file_name().is_some_and(|n| n.to_string_lossy() == format!("{video_id}.jpg")) && p.exists()
    })
}

/// Writes the Explorer thumbnail of `video` as a PNG. Fails when Windows has no
/// thumbnail handler for the format (it never falls back to the file icon).
#[cfg(windows)]
pub fn make_local(video: &Path, out: &Path) -> Result<()> {
    use anyhow::bail;
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
        GetObjectW, ReleaseDC,
    };
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    use windows::Win32::UI::Shell::{
        IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_THUMBNAILONLY,
    };
    use windows::core::HSTRING;

    let (width, height, mut pixels) = unsafe {
        // Each call runs on its own short-lived thread.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(video.as_os_str()), None)?;
        let bitmap = factory.GetImage(SIZE { cx: 320, cy: 180 }, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK)?;

        let mut info = BITMAP::default();
        GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some(&mut info as *mut _ as *mut _));
        let (w, h) = (info.bmWidth, info.bmHeight.abs());
        let mut header = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down rows
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; (w.max(0) * h * 4) as usize];
        let dc = GetDC(None);
        let lines = GetDIBits(dc, bitmap, 0, h as u32, Some(pixels.as_mut_ptr().cast()), &mut header, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(bitmap.into());
        if lines == 0 || w <= 0 || h == 0 {
            bail!("no thumbnail pixels");
        }
        (w as u32, h as u32, pixels)
    };
    // BGRA to RGBA; video thumbnails are opaque but the alpha byte is often 0.
    for px in pixels.chunks_exact_mut(4) {
        px.swap(0, 2);
        px[3] = 255;
    }
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = std::io::BufWriter::new(std::fs::File::create(out)?);
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&pixels)?;
    Ok(())
}

#[cfg(not(windows))]
pub fn make_local(_video: &Path, _out: &Path) -> Result<()> {
    anyhow::bail!("local thumbnails are only made on Windows")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn youtube_thumbnail_is_recognized_by_name() {
        let dir = std::env::temp_dir();
        let local = local_path(&dir, 3);
        assert!(!is_youtube(Some(&local), "abc"));
        assert!(!is_youtube(None, "abc"));
        let yt = youtube_path(&dir, "yt-uploader-test-vid");
        std::fs::write(&yt, b"x").unwrap();
        assert!(is_youtube(Some(&yt), "yt-uploader-test-vid"));
        std::fs::remove_file(&yt).unwrap();
        assert!(!is_youtube(Some(&yt), "yt-uploader-test-vid"), "missing file does not count");
    }

    /// Manual: YT_THUMB_VIDEO=<path to a video> cargo test -- --ignored local_thumbnail
    #[test]
    #[ignore]
    fn local_thumbnail_from_real_video() {
        let video = std::env::var("YT_THUMB_VIDEO").expect("set YT_THUMB_VIDEO");
        let out = std::env::temp_dir().join("yt-uploader-local-thumb.png");
        make_local(Path::new(&video), &out).unwrap();
        assert!(std::fs::metadata(&out).unwrap().len() > 1000);
        println!("{}", out.display());
    }
}
