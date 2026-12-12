use crate::config::{hash_path_id, AppConfig, FitMode, WallpaperKind};
use crate::engine::monitors::MonitorInfo;
use base64::Engine as _;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::{DynamicImage, Rgba, RgbaImage};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFSample, IMFSourceReader, MFCreateAttributes, MFCreateMediaType,
    MFCreateSourceReaderFromURL, MFMediaType_Video, MFShutdown, MFStartup, MFVideoFormat_RGB32,
    MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE,
    MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING,
    MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READERF_ENDOFSTREAM, MF_VERSION,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper, DWPOS_FILL};
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER,
};

/// Generate a cache key encoding source path, file modification time, target dimensions, and fit mode
fn compute_composed_cache_path(
    source_path: &Path,
    target_w: u32,
    target_h: u32,
    fit_mode: FitMode,
) -> PathBuf {
    let mtime = fs::metadata(source_path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let fit_tag = match fit_mode {
        FitMode::Fill => "fill",
        FitMode::Fit => "fit",
        FitMode::Stretch => "stretch",
        FitMode::Center => "center",
    };

    let mut hasher = Sha256::new();
    hasher.update(source_path.to_string_lossy().as_bytes());
    hasher.update(format!("|{mtime}|{target_w}x{target_h}|{fit_tag}").as_bytes());
    let hex: String = hasher.finalize()[..10]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();

    AppConfig::cache_dir().join(format!("wall_{hex}.jpg"))
}

/// Compose an image to exact physical monitor dimensions according to FitMode
pub fn compose_image_for_monitor(
    img: &DynamicImage,
    target_w: u32,
    target_h: u32,
    fit_mode: FitMode,
) -> RgbaImage {
    let tw = target_w.max(1);
    let th = target_h.max(1);
    let (iw, ih) = (img.width().max(1), img.height().max(1));

    match fit_mode {
        FitMode::Stretch => img
            .resize_exact(tw, th, FilterType::CatmullRom)
            .to_rgba8(),
        FitMode::Fill => {
            let scale = (tw as f64 / iw as f64).max(th as f64 / ih as f64);
            let sw = ((iw as f64 * scale).ceil() as u32).max(tw);
            let sh = ((ih as f64 * scale).ceil() as u32).max(th);
            let resized = img.resize_exact(sw, sh, FilterType::CatmullRom).to_rgba8();
            let crop_x = (sw.saturating_sub(tw)) / 2;
            let crop_y = (sh.saturating_sub(th)) / 2;
            imageops::crop_imm(&resized, crop_x, crop_y, tw, th).to_image()
        }
        FitMode::Fit => {
            let mut canvas = RgbaImage::from_pixel(tw, th, Rgba([10, 12, 16, 255]));
            let scale = (tw as f64 / iw as f64).min(th as f64 / ih as f64);
            let sw = ((iw as f64 * scale).round() as u32).clamp(1, tw);
            let sh = ((ih as f64 * scale).round() as u32).clamp(1, th);
            let resized = img.resize_exact(sw, sh, FilterType::CatmullRom).to_rgba8();
            let offset_x = ((tw - sw) / 2) as i64;
            let offset_y = ((th - sh) / 2) as i64;
            imageops::replace(&mut canvas, &resized, offset_x, offset_y);
            canvas
        }
        FitMode::Center => {
            let mut canvas = RgbaImage::from_pixel(tw, th, Rgba([10, 12, 16, 255]));
            let src = img.to_rgba8();
            let crop_x = iw.saturating_sub(tw) / 2;
            let crop_y = ih.saturating_sub(th) / 2;
            let copy_w = iw.min(tw);
            let copy_h = ih.min(th);
            let sub = imageops::crop_imm(&src, crop_x, crop_y, copy_w, copy_h).to_image();
            let dst_x = (tw.saturating_sub(copy_w) / 2) as i64;
            let dst_y = (th.saturating_sub(copy_h) / 2) as i64;
            imageops::replace(&mut canvas, &sub, dst_x, dst_y);
            canvas
        }
    }
}

fn save_rgba_as_jpeg(img: &RgbaImage, out_path: &Path, quality: u8) -> Result<(), String> {
    let rgb = DynamicImage::ImageRgba8(img.clone()).to_rgb8();
    let file = File::create(out_path).map_err(|e| format!("创建图像缓存文件失败: {e}"))?;
    let mut writer = BufWriter::new(file);
    let mut encoder = JpegEncoder::new_with_quality(&mut writer, quality);
    encoder
        .encode_image(&rgb)
        .map_err(|e| format!("编码 JPEG 缓存失败: {e}"))
}

/// Apply a static image file to a specific physical monitor via Windows `IDesktopWallpaper` COM API
pub fn apply_static_image_to_monitor(
    source_path: &Path,
    monitor: &MonitorInfo,
    fit_mode: FitMode,
) -> Result<(), String> {
    if !source_path.exists() {
        return Err(format!("壁纸文件不存在: {}", source_path.display()));
    }

    let tw = monitor.width.max(1) as u32;
    let th = monitor.height.max(1) as u32;
    let cached_path = compute_composed_cache_path(source_path, tw, th, fit_mode);

    if !cached_path.exists() {
        let decoded = image::open(source_path)
            .map_err(|e| format!("解码图片失败 ({}): {e}", source_path.display()))?;
        let composed = compose_image_for_monitor(&decoded, tw, th, fit_mode);
        save_rgba_as_jpeg(&composed, &cached_path, 94)?;
    }

    set_os_wallpaper_for_monitor(&cached_path, monitor)
}

/// Set an already-prepared image path on a specific monitor via an isolated STA COM thread
pub fn set_os_wallpaper_for_monitor(image_path: &Path, monitor: &MonitorInfo) -> Result<(), String> {
    let img_str = image_path.to_string_lossy().to_string();
    let target_mon = monitor.clone();

    std::thread::Builder::new()
        .name("aurawall-com-wallpaper".into())
        .spawn(move || unsafe {
            let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let should_uninit = hr.is_ok();

            let result = (|| -> Result<(), String> {
                let img_wide: Vec<u16> =
                    img_str.encode_utf16().chain(std::iter::once(0)).collect();

                if let Ok(desktop) =
                    CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL)
                {
                    let count = desktop.GetMonitorDevicePathCount().unwrap_or(0);
                    let mut matched_path: Option<PWSTR> = None;
                    let mut all_paths: Vec<PWSTR> = Vec::new();

                    for i in 0..count {
                        if let Ok(dev_pwstr) = desktop.GetMonitorDevicePathAt(i) {
                            if matched_path.is_none() {
                                if let Ok(rc) = desktop.GetMonitorRECT(PCWSTR(dev_pwstr.0)) {
                                    let w = rc.right - rc.left;
                                    let h = rc.bottom - rc.top;
                                    if (rc.left - target_mon.x).abs() <= 4
                                        && (rc.top - target_mon.y).abs() <= 4
                                        && (w - target_mon.width).abs() <= 4
                                        && (h - target_mon.height).abs() <= 4
                                    {
                                        matched_path = Some(dev_pwstr);
                                    }
                                }
                            }
                            all_paths.push(dev_pwstr);
                        }
                    }

                    let chosen = matched_path.or_else(|| {
                        if count == 1 {
                            all_paths.first().copied()
                        } else {
                            all_paths.get(target_mon.index).copied()
                        }
                    });

                    let _ = desktop.SetPosition(DWPOS_FILL);
                    let set_res = match chosen {
                        Some(dev_id) => {
                            desktop.SetWallpaper(PCWSTR(dev_id.0), PCWSTR(img_wide.as_ptr()))
                        }
                        None => desktop.SetWallpaper(PCWSTR::null(), PCWSTR(img_wide.as_ptr())),
                    };

                    for p in all_paths {
                        CoTaskMemFree(Some(p.0 as *const _));
                    }

                    if set_res.is_ok() {
                        return Ok(());
                    }
                }

                // Fallback to SystemParametersInfoW for single monitor / legacy shell state
                SystemParametersInfoW(
                    SPI_SETDESKWALLPAPER,
                    0,
                    Some(img_wide.as_ptr() as *mut _),
                    SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
                )
                .map_err(|e| format!("设置系统桌面壁纸失败: {e}"))
            })();

            if should_uninit {
                CoUninitialize();
            }
            result
        })
        .map_err(|e| format!("启动壁纸设置线程失败: {e}"))?
        .join()
        .map_err(|_| "壁纸设置线程异常终止".to_string())?
}

/// Decode the first readable video frame via Media Foundation SourceReader (returns RGBA image)
pub fn extract_video_first_frame(video_path: &Path) -> Result<RgbaImage, String> {
    let path_str = video_path.to_string_lossy().to_string();
    std::thread::Builder::new()
        .name("aurawall-mf-thumb".into())
        .spawn(move || unsafe {
            let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            let should_uninit = hr.is_ok();
            let res = (|| -> Result<RgbaImage, String> {
                MFStartup(MF_VERSION, 0).map_err(|e| format!("MFStartup 失败: {e}"))?;
                let inner = extract_video_frame_inner(&path_str);
                let _ = MFShutdown();
                inner
            })();
            if should_uninit {
                CoUninitialize();
            }
            res
        })
        .map_err(|e| format!("创建视频缩略图线程失败: {e}"))?
        .join()
        .map_err(|_| "视频缩略图线程异常".to_string())?
}

unsafe fn extract_video_frame_inner(video_path: &str) -> Result<RgbaImage, String> {
    let wide: Vec<u16> = video_path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut attrs: Option<IMFAttributes> = None;
    MFCreateAttributes(&mut attrs, 1).map_err(|e| format!("MFCreateAttributes: {e}"))?;
    let attrs = attrs.ok_or("IMFAttributes 为空")?;
    attrs
        .SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)
        .map_err(|e| format!("设置高级视频处理失败: {e}"))?;

    let reader: IMFSourceReader = MFCreateSourceReaderFromURL(PCWSTR(wide.as_ptr()), &attrs)
        .map_err(|e| format!("无法打开视频文件 ({video_path}): {e}"))?;

    let _ = reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false);
    reader
        .SetStreamSelection(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, true)
        .map_err(|e| format!("未找到视频轨道: {e}"))?;

    let mt = MFCreateMediaType().map_err(|e| format!("MFCreateMediaType: {e}"))?;
    mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
        .map_err(|e| format!("SetGUID Video: {e}"))?;
    mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
        .map_err(|e| format!("SetGUID RGB32: {e}"))?;
    reader
        .SetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, None, &mt)
        .map_err(|e| format!("不支持的视频像素格式转换: {e}"))?;

    let actual_mt = reader
        .GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32)
        .map_err(|e| format!("读取视频帧尺寸失败: {e}"))?;
    let packed = actual_mt
        .GetUINT64(&MF_MT_FRAME_SIZE)
        .map_err(|e| format!("读取视频分辨率失败: {e}"))?;
    let width = ((packed >> 32) as u32).max(1);
    let height = ((packed & 0xFFFF_FFFF) as u32).max(1);

    for _ in 0..45 {
        let mut flags = 0u32;
        let mut sample: Option<IMFSample> = None;
        reader
            .ReadSample(
                MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                0,
                None,
                Some(&mut flags),
                None,
                Some(&mut sample),
            )
            .map_err(|e| format!("读取视频采样帧失败: {e}"))?;

        if (flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
            break;
        }
        let Some(sample) = sample else {
            continue;
        };

        let buffer = sample
            .ConvertToContiguousBuffer()
            .map_err(|e| format!("转换连续帧缓冲失败: {e}"))?;
        let mut ptr = std::ptr::null_mut::<u8>();
        let mut cur_len = 0u32;
        buffer
            .Lock(&mut ptr, None, Some(&mut cur_len))
            .map_err(|e| format!("锁定视频缓冲失败: {e}"))?;

        let expected = (width as usize) * (height as usize) * 4;
        let result = if !ptr.is_null() && (cur_len as usize) >= expected {
            let raw = std::slice::from_raw_parts(ptr, expected);
            let mut rgba = Vec::with_capacity(expected);
            // MFVideoFormat_RGB32 is BGRA in little-endian memory
            for px in raw.chunks_exact(4) {
                rgba.push(px[2]);
                rgba.push(px[1]);
                rgba.push(px[0]);
                rgba.push(255);
            }
            RgbaImage::from_raw(width, height, rgba)
                .ok_or_else(|| "组装视频帧图像失败".to_string())
        } else {
            // Handle stride padding if buffer length > expected
            let stride = (cur_len as usize) / (height as usize).max(1);
            if !ptr.is_null() && stride >= (width as usize) * 4 {
                let raw = std::slice::from_raw_parts(ptr, cur_len as usize);
                let mut rgba = Vec::with_capacity(expected);
                for y in 0..(height as usize) {
                    let row = &raw[y * stride..y * stride + (width as usize) * 4];
                    for px in row.chunks_exact(4) {
                        rgba.push(px[2]);
                        rgba.push(px[1]);
                        rgba.push(px[0]);
                        rgba.push(255);
                    }
                }
                RgbaImage::from_raw(width, height, rgba)
                    .ok_or_else(|| "按行组装视频帧失败".to_string())
            } else {
                Err("视频帧缓冲区尺寸异常".to_string())
            }
        };

        let _ = buffer.Unlock();
        return result;
    }

    Err("未能从视频提取有效画面帧".to_string())
}

/// Ensure a 16:9 preview thumbnail exists and return its `data:image/jpeg;base64,...` URL.
/// For videos, also caches a full-frame poster so the underlying static desktop matches seamlessly.
pub fn ensure_thumbnail_data_url(path: &Path, kind: WallpaperKind) -> Option<String> {
    if !path.exists() {
        return None;
    }
    let id = hash_path_id(&path.to_string_lossy());
    let thumb_path = AppConfig::thumbs_dir().join(format!("thumb_{id}.jpg"));

    if !thumb_path.exists() {
        let dyn_img: DynamicImage = match kind {
            WallpaperKind::Image | WallpaperKind::Gif => image::open(path).ok()?,
            WallpaperKind::Video => {
                let frame = extract_video_first_frame(path).ok()?;
                let poster_path = AppConfig::cache_dir().join(format!("poster_{id}.jpg"));
                if !poster_path.exists() {
                    let _ = save_rgba_as_jpeg(&frame, &poster_path, 92);
                }
                DynamicImage::ImageRgba8(frame)
            }
        };

        let thumb_rgba = compose_image_for_monitor(&dyn_img, 400, 225, FitMode::Fill);
        save_rgba_as_jpeg(&thumb_rgba, &thumb_path, 85).ok()?;
    }

    let bytes = fs::read(&thumb_path).ok()?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:image/jpeg;base64,{b64}"))
}

/// Apply the cached video poster frame to the OS static wallpaper underneath the live video window
/// so transitions and app exits never show a jarring black void.
pub fn apply_video_poster_underlay(video_path: &Path, monitor: &MonitorInfo, fit_mode: FitMode) {
    let id = hash_path_id(&video_path.to_string_lossy());
    let poster_path = AppConfig::cache_dir().join(format!("poster_{id}.jpg"));
    if !poster_path.exists() {
        if let Ok(frame) = extract_video_first_frame(video_path) {
            let _ = save_rgba_as_jpeg(&frame, &poster_path, 92);
        }
    }
    if poster_path.exists() {
        let _ = apply_static_image_to_monitor(&poster_path, monitor, fit_mode);
    }
}
