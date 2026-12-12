#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

fn main() {
    // Enable Per-Monitor V2 DPI awareness before creating any Win32 or WebView windows
    // so multi-monitor physical pixel coordinates align 1:1 across mixed-DPI displays.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    aurawall_lib::run();
}
