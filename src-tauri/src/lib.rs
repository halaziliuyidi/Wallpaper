pub mod autostart;
pub mod commands;
pub mod config;
pub mod engine;

use config::CloseAction;
use engine::WallpaperEngine;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

pub fn show_and_focus_settings(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn setup_system_tray(app: &AppHandle, engine: WallpaperEngine) -> tauri::Result<()> {
    let open_item = MenuItem::with_id(app, "open", "打开壁纸设置", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let pause_item = MenuItem::with_id(
        app,
        "toggle_pause",
        "暂停 / 恢复动态壁纸",
        true,
        None::<&str>,
    )?;
    let mute_item =
        MenuItem::with_id(app, "toggle_mute", "全局静音 / 取消静音", true, None::<&str>)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出 AuraWall", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[&open_item, &sep1, &pause_item, &mute_item, &sep2, &quit_item],
    )?;

    let mut builder = TrayIconBuilder::with_id("aurawall-tray")
        .tooltip("AuraWall · 多屏动态壁纸")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "open" => {
                show_and_focus_settings(app);
            }
            "toggle_pause" => {
                let snap = engine.toggle_manual_paused();
                let _ = app.emit("aurawall://state-changed", snap);
            }
            "toggle_mute" => {
                let snap = engine.toggle_global_muted();
                let _ = app.emit("aurawall://state-changed", snap);
            }
            "quit" => {
                engine.shutdown();
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_and_focus_settings(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}

pub fn run() {
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .try_init();

    let is_autostart_launch = std::env::args().any(|a| a == "--autostart" || a == "--minimized");
    let engine = WallpaperEngine::new();
    let engine_for_setup = engine.clone();
    let engine_for_close = engine.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_and_focus_settings(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(engine)
        .setup(move |app| {
            let handle = app.handle().clone();
            setup_system_tray(&handle, engine_for_setup.clone())?;

            // Decide whether to pop up the settings UI:
            // Rule 1: First run OR no configured valid wallpaper on any connected monitor -> MUST show settings!
            // Rule 2: Already configured -> show settings unless launched via --autostart or user enabled start_minimized.
            let needs_setup = engine_for_setup.needs_initial_setup();
            let start_minimized = engine_for_setup.start_minimized_enabled();

            if needs_setup || (!is_autostart_launch && !start_minimized) {
                show_and_focus_settings(&handle);
            }

            // Restore wallpapers & start background occlusion/shell watchdog off the UI startup path
            let bg_engine = engine_for_setup.clone();
            let bg_handle = handle.clone();
            std::thread::Builder::new()
                .name("aurawall-bootstrap".into())
                .spawn(move || {
                    bg_engine.restore_all_wallpapers();
                    let _ = bg_handle.emit("aurawall://state-changed", bg_engine.snapshot());
                    bg_engine.start_background_watchdog(bg_handle);
                })
                .ok();

            Ok(())
        })
        .on_window_event(move |window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    match engine_for_close.close_action() {
                        CloseAction::MinimizeToTray => {
                            api.prevent_close();
                            let _ = window.hide();
                        }
                        CloseAction::ExitApp => {
                            engine_for_close.shutdown();
                        }
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_state,
            commands::set_monitor_wallpaper,
            commands::update_monitor_options,
            commands::clear_monitor_wallpaper,
            commands::remove_library_item,
            commands::update_system_settings,
            commands::set_manual_paused,
            commands::set_global_muted,
            commands::refresh_monitors,
            commands::clear_cache,
            commands::open_folder_in_explorer,
        ])
        .run(tauri::generate_context!())
        .expect("AuraWall 启动失败");
}
