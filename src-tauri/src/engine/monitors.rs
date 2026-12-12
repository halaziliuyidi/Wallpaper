use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, DISPLAY_DEVICEW, HDC, HMONITOR,
    MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub id: String,
    pub index: usize,
    pub name: String,
    pub device_name: String,
    pub model_name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub work_x: i32,
    pub work_y: i32,
    pub work_width: i32,
    pub work_height: i32,
    pub is_primary: bool,
}

impl MonitorInfo {
    pub fn rect_tuple(&self) -> (i32, i32, i32, i32) {
        (self.x, self.y, self.width, self.height)
    }

    pub fn work_rect(&self) -> RECT {
        RECT {
            left: self.work_x,
            top: self.work_y,
            right: self.work_x + self.work_width,
            bottom: self.work_y + self.work_height,
        }
    }
}

struct RawMonitorRow {
    device_name: String,
    pnp_id: Option<String>,
    model_name: String,
    rect: RECT,
    work_rect: RECT,
    is_primary: bool,
}

static PNP_CACHE: Mutex<BTreeMap<String, (String, String, u32)>> = Mutex::new(BTreeMap::new());
const MAX_PNP_MISSES: u32 = 3;

fn parse_pnp_segment(device_id: &str) -> Option<String> {
    let seg = device_id
        .split(['\\', '#'])
        .find(|s| !s.is_empty() && *s != "MONITOR" && *s != "DISPLAY" && *s != "?")
        .unwrap_or_default()
        .to_ascii_lowercase();
    (!seg.is_empty()).then_some(seg)
}

fn query_display_hardware(device_name: &str) -> (Option<String>, String) {
    let mut dd = DISPLAY_DEVICEW {
        cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
        ..Default::default()
    };
    let wide: Vec<u16> = device_name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let live = unsafe {
        if EnumDisplayDevicesW(PCWSTR(wide.as_ptr()), 0, &mut dd, 0).as_bool() {
            let raw_id = String::from_utf16_lossy(&dd.DeviceID)
                .trim_end_matches('\0')
                .to_string();
            let raw_str = String::from_utf16_lossy(&dd.DeviceString)
                .trim_end_matches('\0')
                .trim()
                .to_string();
            (parse_pnp_segment(&raw_id), raw_str)
        } else {
            (None, String::new())
        }
    };

    let mut cache = PNP_CACHE.lock();
    match live.0 {
        Some(pnp) => {
            let model = if live.1.is_empty() {
                pnp.to_uppercase()
            } else {
                live.1
            };
            cache.insert(device_name.to_string(), (pnp.clone(), model.clone(), 0));
            (Some(pnp), model)
        }
        None => {
            if let Some((cached_pnp, cached_model, misses)) = cache.get_mut(device_name) {
                *misses += 1;
                if *misses <= MAX_PNP_MISSES {
                    return (Some(cached_pnp.clone()), cached_model.clone());
                }
            }
            let fallback_model = if live.1.is_empty() {
                "通用显示器".to_string()
            } else {
                live.1
            };
            (None, fallback_model)
        }
    }
}

fn assign_stable_ids(rows: &[RawMonitorRow]) -> Vec<String> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for r in rows {
        if let Some(p) = &r.pnp_id {
            *counts.entry(p.clone()).or_insert(0) += 1;
        }
    }

    rows.iter()
        .map(|r| {
            let clean_dev = r.device_name.trim_start_matches(r"\\.\");
            match &r.pnp_id {
                Some(p) if counts.get(p).copied().unwrap_or(0) > 1 => {
                    format!("edid-{p}-{clean_dev}")
                }
                Some(p) => format!("edid-{p}"),
                None => format!("win-{clean_dev}"),
            }
        })
        .collect()
}

pub fn enumerate_monitors() -> Vec<MonitorInfo> {
    let mut rows: Vec<RawMonitorRow> = Vec::new();
    unsafe {
        let lparam = LPARAM(&mut rows as *mut Vec<RawMonitorRow> as isize);
        let _ = EnumDisplayMonitors(None, None, Some(enum_monitor_proc), lparam);
    }

    // Sort deterministically: primary first, then left-to-right, top-to-bottom
    rows.sort_by(|a, b| {
        b.is_primary
            .cmp(&a.is_primary)
            .then(a.rect.left.cmp(&b.rect.left))
            .then(a.rect.top.cmp(&b.rect.top))
    });

    let ids = assign_stable_ids(&rows);

    rows.into_iter()
        .zip(ids)
        .enumerate()
        .map(|(idx, (r, id))| {
            let num = idx + 1;
            let name = if r.is_primary {
                format!("显示器 {num} · 主屏幕")
            } else {
                format!("显示器 {num}")
            };
            MonitorInfo {
                id,
                index: idx,
                name,
                device_name: r.device_name,
                model_name: r.model_name,
                x: r.rect.left,
                y: r.rect.top,
                width: (r.rect.right - r.rect.left).max(1),
                height: (r.rect.bottom - r.rect.top).max(1),
                work_x: r.work_rect.left,
                work_y: r.work_rect.top,
                work_width: (r.work_rect.right - r.work_rect.left).max(1),
                work_height: (r.work_rect.bottom - r.work_rect.top).max(1),
                is_primary: r.is_primary,
            }
        })
        .collect()
}

unsafe extern "system" fn enum_monitor_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let rows = &mut *(lparam.0 as *mut Vec<RawMonitorRow>);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;

    if !GetMonitorInfoW(hmon, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool() {
        return BOOL(1);
    }

    let device_name = String::from_utf16_lossy(&info.szDevice)
        .trim_end_matches('\0')
        .to_string();
    let (pnp_id, model_name) = query_display_hardware(&device_name);

    rows.push(RawMonitorRow {
        device_name,
        pnp_id,
        model_name,
        rect: info.monitorInfo.rcMonitor,
        work_rect: info.monitorInfo.rcWork,
        is_primary: (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0,
    });

    BOOL(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_edid_from_both_formats() {
        assert_eq!(
            parse_pnp_segment("MONITOR\\DELA0BC\\5&2f3acdbc&0&UID8194"),
            Some("dela0bc".to_string())
        );
        assert_eq!(
            parse_pnp_segment(
                r"\\?\DISPLAY#SAM7123#5&1234&0&UID1#{e6f07b5f-97c8-4631-a4cf-07749b5c6c5b}"
            ),
            Some("sam7123".to_string())
        );
    }

    #[test]
    fn enumerates_real_display_monitors() {
        let monitors = enumerate_monitors();
        assert!(!monitors.is_empty());
        for m in &monitors {
            assert!(m.width > 0 && m.height > 0);
            assert!(!m.id.is_empty());
        }
    }
}
