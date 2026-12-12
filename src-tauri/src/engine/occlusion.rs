use crate::engine::monitors::MonitorInfo;
use std::collections::HashMap;
use std::ffi::c_void;
use windows::core::BOOL;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_NOT_PRESENT};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetLayeredWindowAttributes, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, GWL_EXSTYLE, GWL_STYLE, LWA_ALPHA,
    WS_CHILD, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

/// Returns true if Windows is currently locked, displaying a screensaver, or in an inactive user session
pub fn is_session_locked() -> bool {
    unsafe {
        matches!(SHQueryUserNotificationState(), Ok(state) if state == QUNS_NOT_PRESENT)
    }
}

/// Returns true if the PC is currently running on battery (DC power)
pub fn is_running_on_battery() -> bool {
    unsafe {
        let mut status = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut status).is_ok() {
            // ACLineStatus == 0 means offline (battery), 1 means AC power, 255 means unknown
            status.ACLineStatus == 0
        } else {
            false
        }
    }
}

struct WindowCollectCtx {
    own_pid: u32,
    rects: Vec<RECT>,
}

/// Collect visible, non-cloaked, opaque foreground/normal application window bounds.
/// Excludes our own process windows (so users tweaking volume/wallpapers in AuraWall Settings
/// can immediately see and hear the wallpaper updating behind the settings window!).
fn collect_covering_windows() -> Vec<RECT> {
    let mut ctx = WindowCollectCtx {
        own_pid: unsafe { GetCurrentProcessId() },
        rects: Vec::with_capacity(32),
    };
    unsafe {
        let _ = EnumWindows(
            Some(enum_covering_windows_proc),
            LPARAM(&mut ctx as *mut WindowCollectCtx as isize),
        );
    }
    ctx.rects
}

unsafe extern "system" fn enum_covering_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut WindowCollectCtx);

    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return BOOL(1);
    }

    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == ctx.own_pid {
        return BOOL(1);
    }

    let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
    if (style & WS_CHILD.0) != 0 {
        return BOOL(1);
    }

    let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    // Skip click-through transparent overlays
    if (ex_style & WS_EX_TRANSPARENT.0) != 0 {
        return BOOL(1);
    }
    // Skip non-activating tiny tool windows / HUD popups
    if (ex_style & WS_EX_TOOLWINDOW.0) != 0 && (ex_style & WS_EX_NOACTIVATE.0) != 0 {
        return BOOL(1);
    }

    // Skip DWM-cloaked windows (suspended UWP apps, windows on other virtual desktops)
    let mut cloaked: u32 = 0;
    if DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut c_void,
        std::mem::size_of::<u32>() as u32,
    )
    .is_ok()
        && cloaked != 0
    {
        return BOOL(1);
    }

    // If layered window has low alpha (<180), treat as translucent and non-occluding
    if (ex_style & WS_EX_LAYERED.0) != 0 {
        let mut cr = COLORREF(0);
        let mut alpha: u8 = 255;
        let mut flags = Default::default();
        if GetLayeredWindowAttributes(hwnd, Some(&mut cr), Some(&mut alpha), Some(&mut flags))
            .is_ok()
            && (flags & LWA_ALPHA) != Default::default()
            && alpha < 180
        {
            return BOOL(1);
        }
    }

    // Filter out desktop shell classes
    let mut cls_buf = [0u16; 128];
    let cls_len = GetClassNameW(hwnd, &mut cls_buf) as usize;
    if cls_len > 0 {
        let cls = String::from_utf16_lossy(&cls_buf[..cls_len]);
        match cls.as_str() {
            "Progman"
            | "WorkerW"
            | "SHELLDLL_DefView"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Windows.UI.Core.CoreWindow"
            | "XamlExplorerHostIslandWindow" => return BOOL(1),
            _ => {}
        }
    }

    // Prefer accurate visual bounds without invisible Win10/11 resize shadow border
    let mut rc = RECT::default();
    let got_dwm_bounds = DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS,
        &mut rc as *mut RECT as *mut c_void,
        std::mem::size_of::<RECT>() as u32,
    )
    .is_ok();

    if !got_dwm_bounds && GetWindowRect(hwnd, &mut rc).is_err() {
        return BOOL(1);
    }

    if (rc.right - rc.left) >= 200 && (rc.bottom - rc.top) >= 150 {
        ctx.rects.push(rc);
    }

    BOOL(1)
}

/// Evaluate per-monitor occlusion state using a fast 20x12 (240-cell) bitmask union grid.
/// Accurately detects both single maximized/fullscreen windows AND side-by-side split windows
/// covering >= `threshold_percent` of each monitor's work area.
pub fn evaluate_monitors_occlusion(
    monitors: &[MonitorInfo],
    threshold_percent: u8,
) -> HashMap<String, (bool, u8)> {
    let windows = collect_covering_windows();
    let threshold = threshold_percent.clamp(50, 100);
    let mut out = HashMap::with_capacity(monitors.len());

    const GRID_X: usize = 20;
    const GRID_Y: usize = 12;
    const TOTAL_CELLS: usize = GRID_X * GRID_Y; // 240 cells <= 256 bits ([u64; 4])

    for mon in monitors {
        let work = mon.work_rect();
        let ww = (work.right - work.left).max(1);
        let wh = (work.bottom - work.top).max(1);
        let work_area = (ww as i64) * (wh as i64);

        let mut covered_bits = [0u64; 4];
        let mut quick_full = false;

        for wrc in &windows {
            let ix0 = wrc.left.max(work.left);
            let iy0 = wrc.top.max(work.top);
            let ix1 = wrc.right.min(work.right);
            let iy1 = wrc.bottom.min(work.bottom);

            if ix1 <= ix0 || iy1 <= iy0 {
                continue;
            }

            // Fast path: single maximized or fullscreen window meets threshold alone
            let inter_area = ((ix1 - ix0) as i64) * ((iy1 - iy0) as i64);
            if inter_area * 100 >= work_area * (threshold as i64) {
                quick_full = true;
                break;
            }

            // Map intersection onto 20x12 grid
            let gx0 = (((ix0 - work.left) as usize * GRID_X) / (ww as usize)).min(GRID_X);
            let gx1 = (((ix1 - work.left) as usize * GRID_X + (ww as usize / 2)) / (ww as usize))
                .min(GRID_X);
            let gy0 = (((iy0 - work.top) as usize * GRID_Y) / (wh as usize)).min(GRID_Y);
            let gy1 = (((iy1 - work.top) as usize * GRID_Y + (wh as usize / 2)) / (wh as usize))
                .min(GRID_Y);

            for gy in gy0..gy1 {
                for gx in gx0..gx1 {
                    let bit_idx = gy * GRID_X + gx;
                    covered_bits[bit_idx / 64] |= 1u64 << (bit_idx % 64);
                }
            }
        }

        if quick_full {
            out.insert(mon.id.clone(), (true, 100));
        } else {
            let covered_count: u32 = covered_bits.iter().map(|w| w.count_ones()).sum();
            let pct = ((covered_count as usize * 100) / TOTAL_CELLS).min(100) as u8;
            out.insert(mon.id.clone(), (pct >= threshold, pct));
        }
    }

    out
}
