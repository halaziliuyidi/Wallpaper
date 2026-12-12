use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Once;
use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, InvalidateRect, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumWindows, FindWindowExW, FindWindowW,
    GetMessageW, GetWindowLongPtrW, GetWindowRect, IsWindow, PeekMessageW, RegisterClassW,
    RegisterWindowMessageW, SendMessageTimeoutW, SetLayeredWindowAttributes, SetParent,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, GWL_EXSTYLE, GWL_STYLE,
    HTTRANSPARENT, HWND_BOTTOM, LWA_ALPHA, MSG, PM_REMOVE, SMTO_NORMAL, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_SHOWNA,
    WINDOW_EX_STYLE, WM_DISPLAYCHANGE, WM_NCHITTEST, WNDCLASSW, WS_CHILD, WS_CLIPSIBLINGS,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
    WS_EX_TRANSPARENT, WS_OVERLAPPED, WS_POPUP, WS_VISIBLE,
};

pub const WALLPAPER_WND_CLASS: PCWSTR = w!("AuraWallSurfaceHost");
const LISTENER_WND_CLASS: PCWSTR = w!("AuraWallShellListener");
const WM_SPAWN_WORKERW: u32 = 0x052C;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DesktopMountMode {
    /// Win11 24H2 / 25H2+ (Build 26100+ / 26200+): Progman has WS_EX_NOREDIRECTIONBITMAP
    RaisedLayeredProgman,
    /// Classic Win10 / Win11 23H2: Top-level WorkerW sibling behind SHELLDLL_DefView host
    ClassicWorkerW,
    /// Fallback when Explorer shell is initializing
    ProgmanFallback,
}

impl DesktopMountMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::RaisedLayeredProgman => "Win11 24H2/25H2 分层桌面 (Progman DirectX Flip)",
            Self::ClassicWorkerW => "经典桌面层 (WorkerW DirectX Flip)",
            Self::ProgmanFallback => "桌面兼容兜底层 (Progman)",
        }
    }
}

static CLASS_INIT: Once = Once::new();
static WATCHER_INIT: Once = Once::new();
static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);
static EXPLORER_RESTARTED: AtomicBool = AtomicBool::new(false);
static DISPLAY_EPOCH: AtomicU64 = AtomicU64::new(1);

pub fn ensure_window_class_registered() {
    CLASS_INIT.call_once(|| unsafe {
        let Ok(module) = GetModuleHandleW(PCWSTR::null()) else {
            return;
        };
        let hinstance = HINSTANCE(module.0);
        let black_brush: HBRUSH = CreateSolidBrush(COLORREF(0x000000));

        let wc = WNDCLASSW {
            style: Default::default(),
            lpfnWndProc: Some(wallpaper_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: Default::default(),
            hCursor: Default::default(),
            hbrBackground: black_brush,
            lpszMenuName: PCWSTR::null(),
            lpszClassName: WALLPAPER_WND_CLASS,
        };
        let _ = RegisterClassW(&wc);
    });
}

pub fn start_shell_watcher() {
    WATCHER_INIT.call_once(|| {
        std::thread::Builder::new()
            .name("aurawall-shell-watcher".into())
            .spawn(|| unsafe {
                let Ok(module) = GetModuleHandleW(PCWSTR::null()) else {
                    return;
                };
                let hinstance = HINSTANCE(module.0);
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(listener_wnd_proc),
                    hInstance: hinstance,
                    lpszClassName: LISTENER_WND_CLASS,
                    ..Default::default()
                };
                let _ = RegisterClassW(&wc);
                TASKBAR_CREATED_MSG.store(
                    RegisterWindowMessageW(w!("TaskbarCreated")),
                    Ordering::Relaxed,
                );

                // Top-level hidden window (NOT message-only so it receives shell broadcasts)
                let Ok(_hwnd) = CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    LISTENER_WND_CLASS,
                    PCWSTR::null(),
                    WS_OVERLAPPED,
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    Some(hinstance),
                    None,
                ) else {
                    return;
                };

                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            })
            .ok();
    });
}

pub fn take_explorer_restarted() -> bool {
    EXPLORER_RESTARTED.swap(false, Ordering::AcqRel)
}

pub fn current_display_epoch() -> u64 {
    DISPLAY_EPOCH.load(Ordering::Acquire)
}

unsafe extern "system" fn listener_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let tb_msg = TASKBAR_CREATED_MSG.load(Ordering::Relaxed);
    if tb_msg != 0 && msg == tb_msg {
        EXPLORER_RESTARTED.store(true, Ordering::Release);
        return LRESULT(0);
    }
    if msg == WM_DISPLAYCHANGE {
        DISPLAY_EPOCH.fetch_add(1, Ordering::AcqRel);
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn wallpaper_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCHITTEST {
        return LRESULT(HTTRANSPARENT as isize);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// Drain pending Win32 messages on the thread owning a wallpaper HWND
pub fn pump_thread_messages() {
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Detect current desktop composition mode without mutating window hierarchy
pub fn detect_desktop_mode() -> DesktopMountMode {
    unsafe {
        if let Ok(progman) = FindWindowW(w!("Progman"), PCWSTR::null()) {
            let ex_style = GetWindowLongPtrW(progman, GWL_EXSTYLE) as u32;
            if (ex_style & WS_EX_NOREDIRECTIONBITMAP.0) != 0 {
                return DesktopMountMode::RaisedLayeredProgman;
            }
        }
        DesktopMountMode::ClassicWorkerW
    }
}

/// Create a native borderless click-through window on the calling thread
pub fn create_wallpaper_host_window(monitor_rect: (i32, i32, i32, i32)) -> Result<HWND, String> {
    ensure_window_class_registered();
    let (mx, my, mw, mh) = monitor_rect;
    unsafe {
        let module = GetModuleHandleW(PCWSTR::null())
            .map_err(|e| format!("GetModuleHandleW 失败: {e}"))?;
        let hinstance = HINSTANCE(module.0);

        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
            WALLPAPER_WND_CLASS,
            PCWSTR::null(),
            WS_POPUP | WS_CLIPSIBLINGS,
            mx,
            my,
            mw.max(1),
            mh.max(1),
            None,
            None,
            Some(hinstance),
            None,
        )
        .map_err(|e| format!("创建壁纸宿主窗口失败: {e}"))?;

        Ok(hwnd)
    }
}

fn find_classic_worker_after_defview() -> Option<HWND> {
    unsafe {
        let mut defview_host: Option<HWND> = None;
        let _ = EnumWindows(
            Some(enum_find_defview_host),
            LPARAM(&mut defview_host as *mut Option<HWND> as isize),
        );
        let host = defview_host?;
        FindWindowExW(None, Some(host), w!("WorkerW"), PCWSTR::null()).ok()
    }
}

unsafe extern "system" fn enum_find_defview_host(top: HWND, lparam: LPARAM) -> BOOL {
    let slot = &mut *(lparam.0 as *mut Option<HWND>);
    if slot.is_some() {
        return BOOL(0);
    }
    if FindWindowExW(Some(top), None, w!("SHELLDLL_DefView"), PCWSTR::null()).is_ok() {
        *slot = Some(top);
        return BOOL(0);
    }
    BOOL(1)
}

/// Mount a wallpaper HWND directly behind the desktop icons for the target monitor.
/// Supports both Windows 11 24H2/25H2+ Raised Desktop (`WS_EX_NOREDIRECTIONBITMAP`)
/// and Classic Windows 10/11 WorkerW hierarchies.
pub fn attach_window_to_desktop(
    hwnd: HWND,
    monitor_rect: (i32, i32, i32, i32),
) -> Result<DesktopMountMode, String> {
    let (mx, my, mw, mh) = monitor_rect;
    unsafe {
        let progman = FindWindowW(w!("Progman"), PCWSTR::null())
            .map_err(|e| format!("未找到桌面管理器 Progman: {e}"))?;

        let progman_ex = GetWindowLongPtrW(progman, GWL_EXSTYLE) as u32;
        let is_raised_desktop = (progman_ex & WS_EX_NOREDIRECTIONBITMAP.0) != 0;

        if is_raised_desktop {
            // Windows 11 24H2 / 25H2 (Build 26100 / 26200+):
            // Ensure child WorkerW exists under Progman without spamming 0x052C
            if FindWindowExW(Some(progman), None, w!("WorkerW"), PCWSTR::null()).is_err() {
                let mut res = 0usize;
                let _ = SendMessageTimeoutW(
                    progman,
                    WM_SPAWN_WORKERW,
                    WPARAM(0xD),
                    LPARAM(0x1),
                    SMTO_NORMAL,
                    1000,
                    Some(&mut res),
                );
            }

            let shell_def_view =
                FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), PCWSTR::null()).ok();
            let child_worker_w =
                FindWindowExW(Some(progman), None, w!("WorkerW"), PCWSTR::null()).ok();

            // Per Microsoft guidance for raised desktop: child of Progman with WS_EX_LAYERED (alpha=255),
            // Z-ordered immediately below SHELLDLL_DefView and above WorkerW.
            let new_ex = (WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT).0
                as isize;
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex);
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);

            let new_style = (WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS).0 as isize;
            SetWindowLongPtrW(hwnd, GWL_STYLE, new_style);

            SetParent(hwnd, Some(progman))
                .map_err(|e| format!("挂载窗口到 Progman 失败: {e}"))?;

            let mut parent_rc = RECT::default();
            let _ = GetWindowRect(progman, &mut parent_rc);
            let rel_x = mx - parent_rc.left;
            let rel_y = my - parent_rc.top;

            if let Some(def_view) = shell_def_view {
                let _ = SetWindowPos(
                    hwnd,
                    Some(def_view),
                    rel_x,
                    rel_y,
                    mw.max(1),
                    mh.max(1),
                    SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                );
            } else {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    rel_x,
                    rel_y,
                    mw.max(1),
                    mh.max(1),
                    SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                );
            }

            if let Some(ww) = child_worker_w {
                if IsWindow(Some(ww)).as_bool() {
                    let _ = SetWindowPos(
                        ww,
                        Some(HWND_BOTTOM),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }

            let _ = ShowWindow(hwnd, SW_SHOWNA);
            return Ok(DesktopMountMode::RaisedLayeredProgman);
        }

        // Classic Windows 10 / Windows 11 <=23H2 path
        let mut target_worker = find_classic_worker_after_defview();
        if target_worker.is_none() {
            let mut res = 0usize;
            let _ = SendMessageTimeoutW(
                progman,
                WM_SPAWN_WORKERW,
                WPARAM(0xD),
                LPARAM(0x1),
                SMTO_NORMAL,
                1000,
                Some(&mut res),
            );
            target_worker = find_classic_worker_after_defview();
        }

        let (parent_hwnd, mode) = match target_worker {
            Some(w) => (w, DesktopMountMode::ClassicWorkerW),
            None => (progman, DesktopMountMode::ProgmanFallback),
        };

        let new_style = (WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS).0 as isize;
        SetWindowLongPtrW(hwnd, GWL_STYLE, new_style);
        SetParent(hwnd, Some(parent_hwnd))
            .map_err(|e| format!("挂载窗口到 WorkerW 失败: {e}"))?;

        let mut parent_rc = RECT::default();
        let _ = GetWindowRect(parent_hwnd, &mut parent_rc);
        let rel_x = mx - parent_rc.left;
        let rel_y = my - parent_rc.top;

        let _ = SetWindowPos(
            hwnd,
            None,
            rel_x,
            rel_y,
            mw.max(1),
            mh.max(1),
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNA);

        Ok(mode)
    }
}

/// Re-assert Z-order and bounds for an already-attached window without re-spawning WorkerW
pub fn update_attached_window_bounds(hwnd: HWND, monitor_rect: (i32, i32, i32, i32)) {
    let (mx, my, mw, mh) = monitor_rect;
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return;
        }
        if let Ok(progman) = FindWindowW(w!("Progman"), PCWSTR::null()) {
            let progman_ex = GetWindowLongPtrW(progman, GWL_EXSTYLE) as u32;
            let is_raised = (progman_ex & WS_EX_NOREDIRECTIONBITMAP.0) != 0;
            if is_raised {
                let mut parent_rc = RECT::default();
                let _ = GetWindowRect(progman, &mut parent_rc);
                let rel_x = mx - parent_rc.left;
                let rel_y = my - parent_rc.top;
                let shell_def_view =
                    FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), PCWSTR::null())
                        .ok();
                if let Some(def_view) = shell_def_view {
                    let _ = SetWindowPos(
                        hwnd,
                        Some(def_view),
                        rel_x,
                        rel_y,
                        mw.max(1),
                        mh.max(1),
                        SWP_NOACTIVATE,
                    );
                } else {
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        rel_x,
                        rel_y,
                        mw.max(1),
                        mh.max(1),
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                }
                if let Ok(ww) = FindWindowExW(Some(progman), None, w!("WorkerW"), PCWSTR::null()) {
                    let _ = SetWindowPos(
                        ww,
                        Some(HWND_BOTTOM),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
                return;
            }
        }

        if let Some(ww) = find_classic_worker_after_defview() {
            let mut parent_rc = RECT::default();
            let _ = GetWindowRect(ww, &mut parent_rc);
            let _ = SetWindowPos(
                hwnd,
                None,
                mx - parent_rc.left,
                my - parent_rc.top,
                mw.max(1),
                mh.max(1),
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
    }
}

/// Force Explorer shell surfaces to repaint after removing a dynamic wallpaper window
pub fn refresh_desktop_surface() {
    unsafe {
        if let Ok(progman) = FindWindowW(w!("Progman"), PCWSTR::null()) {
            let _ = InvalidateRect(Some(progman), None, true);
            if let Ok(defview) =
                FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), PCWSTR::null())
            {
                let _ = InvalidateRect(Some(defview), None, true);
            }
            if let Ok(ww) = FindWindowExW(Some(progman), None, w!("WorkerW"), PCWSTR::null()) {
                let _ = InvalidateRect(Some(ww), None, true);
            }
        }
        if let Some(classic_ww) = find_classic_worker_after_defview() {
            let _ = InvalidateRect(Some(classic_ww), None, true);
        }
        let _ = InvalidateRect(None, None, true);
    }
}
