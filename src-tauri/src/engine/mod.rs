pub mod desktop_layer;
pub mod image_wallpaper;
pub mod monitors;
pub mod occlusion;
pub mod video_player;

use crate::autostart;
use crate::config::{
    AppConfig, CloseAction, FitMode, MonitorWallpaperConfig, SystemSettings, WallpaperKind,
};
use desktop_layer::{
    current_display_epoch, detect_desktop_mode, refresh_desktop_surface, start_shell_watcher,
    take_explorer_restarted,
};
use image_wallpaper::{
    apply_static_image_to_monitor, apply_video_poster_underlay, ensure_thumbnail_data_url,
};
use monitors::{enumerate_monitors, MonitorInfo};
use occlusion::{evaluate_monitors_occlusion, is_running_on_battery, is_session_locked};
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use video_player::DynamicWallpaperSession;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorRuntimeStatus {
    pub monitor: MonitorInfo,
    pub wallpaper: Option<MonitorWallpaperConfig>,
    pub thumbnail_data_url: Option<String>,
    /// "unconfigured" | "static" | "playing" | "paused_occluded" | "paused_manual" | "paused_system" | "error"
    pub playback_state: String,
    pub is_occluded: bool,
    pub occlusion_percent: u8,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryItemView {
    pub id: String,
    pub path: String,
    pub name: String,
    pub kind: WallpaperKind,
    pub added_at_ms: u64,
    pub exists: bool,
    pub thumbnail_data_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateSnapshot {
    pub first_run: bool,
    pub needs_setup: bool,
    pub manual_paused: bool,
    pub global_muted: bool,
    pub on_battery: bool,
    pub session_locked: bool,
    pub desktop_mode_label: String,
    pub config_dir: String,
    pub cache_dir: String,
    pub active_dynamic_count: usize,
    pub monitors: Vec<MonitorRuntimeStatus>,
    pub library: Vec<LibraryItemView>,
    pub system: SystemSettings,
}

struct EngineInner {
    config: AppConfig,
    monitors: Vec<MonitorInfo>,
    sessions: HashMap<String, DynamicWallpaperSession>,
    occlusion_map: HashMap<String, (bool, u8)>,
    thumb_cache: HashMap<String, String>,
    manual_paused: bool,
    global_muted: bool,
    on_battery: bool,
    session_locked: bool,
    last_display_epoch: u64,
}

#[derive(Clone)]
pub struct WallpaperEngine {
    inner: Arc<Mutex<EngineInner>>,
}

impl WallpaperEngine {
    pub fn new() -> Self {
        start_shell_watcher();
        let config = AppConfig::load();
        let monitors = enumerate_monitors();
        let epoch = current_display_epoch();

        Self {
            inner: Arc::new(Mutex::new(EngineInner {
                config,
                monitors,
                sessions: HashMap::new(),
                occlusion_map: HashMap::new(),
                thumb_cache: HashMap::new(),
                manual_paused: false,
                global_muted: false,
                on_battery: is_running_on_battery(),
                session_locked: false,
                last_display_epoch: epoch,
            })),
        }
    }

    pub fn needs_initial_setup(&self) -> bool {
        let guard = self.inner.lock();
        let ids: Vec<String> = guard.monitors.iter().map(|m| m.id.clone()).collect();
        guard.config.needs_initial_setup(&ids)
    }

    pub fn start_minimized_enabled(&self) -> bool {
        self.inner.lock().config.system.start_minimized
    }

    pub fn close_action(&self) -> CloseAction {
        self.inner.lock().config.system.close_action
    }

    /// Restore all configured wallpapers for currently connected monitors on startup
    pub fn restore_all_wallpapers(&self) {
        let tasks: Vec<(MonitorInfo, MonitorWallpaperConfig, u32)> = {
            let guard = self.inner.lock();
            let fps = guard.config.system.target_fps;
            guard
                .monitors
                .iter()
                .filter_map(|m| {
                    let cfg = guard.config.monitors.get(&m.id)?.clone();
                    if Path::new(&cfg.path).exists() {
                        Some((m.clone(), cfg, fps))
                    } else {
                        None
                    }
                })
                .collect()
        };

        for (mon, cfg, fps) in tasks {
            let _ = self.activate_wallpaper_internal(&mon, &cfg, fps);
        }
    }

    fn activate_wallpaper_internal(
        &self,
        monitor: &MonitorInfo,
        cfg: &MonitorWallpaperConfig,
        target_fps: u32,
    ) -> Result<(), String> {
        let path = Path::new(&cfg.path);
        if !path.exists() {
            return Err(format!("文件不存在: {}", cfg.path));
        }

        // Warm thumbnail cache
        if let Some(data_url) = ensure_thumbnail_data_url(path, cfg.kind) {
            self.inner
                .lock()
                .thumb_cache
                .insert(cfg.path.clone(), data_url);
        }

        // Stop any existing dynamic session on this monitor first
        let old_session = self.inner.lock().sessions.remove(&monitor.id);
        if let Some(mut old) = old_session {
            old.stop_and_join();
        }

        match cfg.kind {
            WallpaperKind::Image => {
                apply_static_image_to_monitor(path, monitor, cfg.fit_mode)?;
                refresh_desktop_surface();
            }
            WallpaperKind::Video | WallpaperKind::Gif => {
                if cfg.kind == WallpaperKind::Video {
                    apply_video_poster_underlay(path, monitor, cfg.fit_mode);
                }
                let (effective_audio, init_paused) = {
                    let guard = self.inner.lock();
                    let audio = cfg.audio_enabled && !guard.global_muted;
                    let occ = guard
                        .occlusion_map
                        .get(&monitor.id)
                        .map(|v| v.0)
                        .unwrap_or(false);
                    let paused = guard.manual_paused
                        || (guard.config.system.pause_on_lock && guard.session_locked)
                        || (guard.config.system.pause_on_battery && guard.on_battery)
                        || (guard.config.system.global_occlusion_enabled
                            && cfg.pause_on_occlusion
                            && occ);
                    (audio, paused)
                };

                let session = DynamicWallpaperSession::spawn(
                    cfg.path.clone(),
                    cfg.kind,
                    monitor.rect_tuple(),
                    cfg.fit_mode,
                    effective_audio,
                    cfg.volume,
                    target_fps,
                    init_paused,
                )?;
                self.inner.lock().sessions.insert(monitor.id.clone(), session);
            }
        }

        Ok(())
    }

    /// Assign a wallpaper file to one monitor (or all connected monitors if `apply_to_all` is true)
    pub fn set_wallpaper_file(
        &self,
        monitor_id: &str,
        file_path: &str,
        apply_to_all: bool,
    ) -> Result<AppStateSnapshot, String> {
        let path = Path::new(file_path);
        if !path.exists() {
            return Err(format!("所选文件不存在: {file_path}"));
        }
        let kind = WallpaperKind::from_path(path).ok_or_else(|| {
            "不支持的文件格式。支持图片 (PNG/JPG/WebP/BMP/GIF) 与视频 (MP4/WebM/MKV/MOV/AVI)"
                .to_string()
        })?;

        let (targets, target_fps) = {
            let mut guard = self.inner.lock();
            let mons: Vec<MonitorInfo> = if apply_to_all {
                guard.monitors.clone()
            } else {
                guard
                    .monitors
                    .iter()
                    .filter(|m| m.id == monitor_id)
                    .cloned()
                    .collect()
            };

            if mons.is_empty() {
                return Err(format!("未找到目标显示器: {monitor_id}"));
            }

            let mut pairs = Vec::with_capacity(mons.len());
            for (idx, mon) in mons.into_iter().enumerate() {
                let prev = guard.config.monitors.get(&mon.id).cloned();
                let mut mcfg = MonitorWallpaperConfig::new(
                    mon.id.clone(),
                    file_path.to_string(),
                    kind,
                );
                if let Some(p) = prev {
                    mcfg.fit_mode = p.fit_mode;
                    mcfg.volume = p.volume;
                    mcfg.pause_on_occlusion = p.pause_on_occlusion;
                    // Keep audio setting; if applying same video across multiple screens at once,
                    // enable audio only on first screen when user had audio on to prevent echo!
                    mcfg.audio_enabled = if apply_to_all && idx > 0 {
                        false
                    } else {
                        p.audio_enabled
                    };
                }
                guard.config.monitors.insert(mon.id.clone(), mcfg.clone());
                pairs.push((mon, mcfg));
            }

            guard.config.upsert_library_item(file_path, kind);
            guard.config.first_run = false;
            let _ = guard.config.save();
            (pairs, guard.config.system.target_fps)
        };

        for (mon, mcfg) in targets {
            self.activate_wallpaper_internal(&mon, &mcfg, target_fps)?;
        }

        Ok(self.snapshot())
    }

    /// Update options (fit mode, audio switch, volume, per-screen occlusion pause) dynamically without reloading video!
    pub fn update_monitor_options(
        &self,
        monitor_id: &str,
        fit_mode: Option<FitMode>,
        audio_enabled: Option<bool>,
        volume: Option<u8>,
        pause_on_occlusion: Option<bool>,
    ) -> Result<AppStateSnapshot, String> {
        let mut static_reapply: Option<(MonitorInfo, MonitorWallpaperConfig)> = None;

        {
            let mut guard = self.inner.lock();
            let global_muted = guard.global_muted;
            let manual_paused = guard.manual_paused;
            let session_locked = guard.session_locked;
            let on_battery = guard.on_battery;
            let sys_pause_lock = guard.config.system.pause_on_lock;
            let sys_pause_bat = guard.config.system.pause_on_battery;
            let sys_occ_enabled = guard.config.system.global_occlusion_enabled;
            let mon_occ = guard
                .occlusion_map
                .get(monitor_id)
                .map(|v| v.0)
                .unwrap_or(false);
            let mon_info = guard.monitors.iter().find(|m| m.id == monitor_id).cloned();

            let cfg = guard
                .config
                .monitors
                .get_mut(monitor_id)
                .ok_or_else(|| "该屏幕尚未配置壁纸".to_string())?;

            let mut fit_changed = false;
            if let Some(f) = fit_mode {
                if cfg.fit_mode != f {
                    cfg.fit_mode = f;
                    fit_changed = true;
                }
            }
            if let Some(a) = audio_enabled {
                cfg.audio_enabled = a;
            }
            if let Some(v) = volume {
                cfg.volume = v.min(100);
            }
            if let Some(p) = pause_on_occlusion {
                cfg.pause_on_occlusion = p;
            }

            let updated_cfg = cfg.clone();
            let _ = guard.config.save();

            if updated_cfg.kind == WallpaperKind::Image {
                if fit_changed {
                    if let Some(mi) = mon_info {
                        static_reapply = Some((mi, updated_cfg));
                    }
                }
            } else if let Some(sess) = guard.sessions.get(monitor_id) {
                if fit_changed {
                    sess.set_fit_mode(updated_cfg.fit_mode);
                }
                sess.set_audio(updated_cfg.audio_enabled && !global_muted, updated_cfg.volume);

                let should_pause = manual_paused
                    || (sys_pause_lock && session_locked)
                    || (sys_pause_bat && on_battery)
                    || (sys_occ_enabled && updated_cfg.pause_on_occlusion && mon_occ);
                sess.set_paused(should_pause);
            }
        }

        if let Some((mi, cfg)) = static_reapply {
            apply_static_image_to_monitor(Path::new(&cfg.path), &mi, cfg.fit_mode)?;
        }

        Ok(self.snapshot())
    }

    pub fn clear_monitor_wallpaper(&self, monitor_id: &str) -> Result<AppStateSnapshot, String> {
        let old = {
            let mut guard = self.inner.lock();
            guard.config.monitors.remove(monitor_id);
            let _ = guard.config.save();
            guard.sessions.remove(monitor_id)
        };
        if let Some(mut sess) = old {
            sess.stop_and_join();
        }
        refresh_desktop_surface();
        Ok(self.snapshot())
    }

    pub fn remove_library_item(&self, item_id: &str) -> Result<AppStateSnapshot, String> {
        {
            let mut guard = self.inner.lock();
            guard.config.library.retain(|item| item.id != item_id);
            let _ = guard.config.save();
        }
        Ok(self.snapshot())
    }

    pub fn update_system_settings(
        &self,
        mut settings: SystemSettings,
    ) -> Result<AppStateSnapshot, String> {
        settings.occlusion_threshold_percent = settings.occlusion_threshold_percent.clamp(50, 100);
        if settings.target_fps != 30 && settings.target_fps != 60 && settings.target_fps != 120 {
            settings.target_fps = 60;
        }

        // Apply Windows registry autostart immediately
        autostart::set_autostart(settings.autostart)?;
        settings.autostart = autostart::is_autostart_enabled();

        {
            let mut guard = self.inner.lock();
            guard.config.system = settings.clone();
            guard.config.first_run = false;
            let _ = guard.config.save();

            for (mid, sess) in &guard.sessions {
                sess.set_target_fps(settings.target_fps);
                let mon_occ = guard.occlusion_map.get(mid).map(|v| v.0).unwrap_or(false);
                let mon_pause_occ = guard
                    .config
                    .monitors
                    .get(mid)
                    .map(|c| c.pause_on_occlusion)
                    .unwrap_or(true);

                let should_pause = guard.manual_paused
                    || (settings.pause_on_lock && guard.session_locked)
                    || (settings.pause_on_battery && guard.on_battery)
                    || (settings.global_occlusion_enabled && mon_pause_occ && mon_occ);
                sess.set_paused(should_pause);
            }
        }

        Ok(self.snapshot())
    }

    pub fn set_manual_paused(&self, paused: bool) -> AppStateSnapshot {
        {
            let mut guard = self.inner.lock();
            guard.manual_paused = paused;
            let sys = guard.config.system.clone();
            let locked = guard.session_locked;
            let battery = guard.on_battery;
            let occ_map = guard.occlusion_map.clone();
            let mon_cfgs = guard.config.monitors.clone();

            for (mid, sess) in &guard.sessions {
                let mon_occ = occ_map.get(mid).map(|v| v.0).unwrap_or(false);
                let mon_pause_occ = mon_cfgs
                    .get(mid)
                    .map(|c| c.pause_on_occlusion)
                    .unwrap_or(true);
                let should_pause = paused
                    || (sys.pause_on_lock && locked)
                    || (sys.pause_on_battery && battery)
                    || (sys.global_occlusion_enabled && mon_pause_occ && mon_occ);
                sess.set_paused(should_pause);
            }
        }
        self.snapshot()
    }

    pub fn toggle_manual_paused(&self) -> AppStateSnapshot {
        let next = !self.inner.lock().manual_paused;
        self.set_manual_paused(next)
    }

    pub fn set_global_muted(&self, muted: bool) -> AppStateSnapshot {
        {
            let mut guard = self.inner.lock();
            guard.global_muted = muted;
            let mon_cfgs = guard.config.monitors.clone();
            for (mid, sess) in &guard.sessions {
                if let Some(cfg) = mon_cfgs.get(mid) {
                    sess.set_audio(cfg.audio_enabled && !muted, cfg.volume);
                }
            }
        }
        self.snapshot()
    }

    pub fn toggle_global_muted(&self) -> AppStateSnapshot {
        let next = !self.inner.lock().global_muted;
        self.set_global_muted(next)
    }

    pub fn refresh_monitors(&self) -> AppStateSnapshot {
        self.handle_topology_change();
        self.snapshot()
    }

    pub fn clear_cache(&self) -> Result<AppStateSnapshot, String> {
        let cache_dir = AppConfig::cache_dir();
        let thumbs_dir = AppConfig::thumbs_dir();
        if let Ok(entries) = fs::read_dir(&cache_dir) {
            for entry in entries.flatten() {
                let _ = fs::remove_file(entry.path());
            }
        }
        if let Ok(entries) = fs::read_dir(&thumbs_dir) {
            for entry in entries.flatten() {
                let _ = fs::remove_file(entry.path());
            }
        }
        self.inner.lock().thumb_cache.clear();
        Ok(self.snapshot())
    }

    pub fn shutdown(&self) {
        let (sessions, restore) = {
            let mut guard = self.inner.lock();
            let restore = guard.config.system.restore_wallpaper_on_exit;
            let drained: Vec<DynamicWallpaperSession> =
                guard.sessions.drain().map(|(_, s)| s).collect();
            (drained, restore)
        };
        for mut s in sessions {
            s.stop_and_join();
        }
        if restore {
            refresh_desktop_surface();
        }
    }

    fn handle_topology_change(&self) {
        let new_monitors = enumerate_monitors();
        let mut to_spawn: Vec<(MonitorInfo, MonitorWallpaperConfig, u32)> = Vec::new();
        let mut to_stop: Vec<DynamicWallpaperSession> = Vec::new();

        {
            let mut guard = self.inner.lock();
            let connected_ids: Vec<String> = new_monitors.iter().map(|m| m.id.clone()).collect();

            // Stop sessions for unplugged monitors
            let stale_ids: Vec<String> = guard
                .sessions
                .keys()
                .filter(|id| !connected_ids.contains(id))
                .cloned()
                .collect();
            for sid in stale_ids {
                if let Some(sess) = guard.sessions.remove(&sid) {
                    to_stop.push(sess);
                }
            }

            let fps = guard.config.system.target_fps;
            for mon in &new_monitors {
                if let Some(sess) = guard.sessions.get(&mon.id) {
                    sess.update_bounds(mon.rect_tuple());
                } else if let Some(cfg) = guard.config.monitors.get(&mon.id).cloned() {
                    if Path::new(&cfg.path).exists() {
                        to_spawn.push((mon.clone(), cfg, fps));
                    }
                }
            }

            guard.monitors = new_monitors;
        }

        for mut s in to_stop {
            s.stop_and_join();
        }
        for (mon, cfg, fps) in to_spawn {
            let _ = self.activate_wallpaper_internal(&mon, &cfg, fps);
        }
    }

    /// Start the lightweight 350ms background watchdog for occlusion, battery, lockscreen & explorer self-heal
    pub fn start_background_watchdog(&self, app_handle: AppHandle) {
        let engine = self.clone();
        std::thread::Builder::new()
            .name("aurawall-watchdog".into())
            .spawn(move || loop {
                std::thread::sleep(Duration::from_millis(350));

                if take_explorer_restarted() {
                    std::thread::sleep(Duration::from_millis(500));
                    let guard = engine.inner.lock();
                    for sess in guard.sessions.values() {
                        sess.request_remount();
                    }
                }

                let cur_epoch = current_display_epoch();
                let need_topo = {
                    let mut guard = engine.inner.lock();
                    if cur_epoch != guard.last_display_epoch {
                        guard.last_display_epoch = cur_epoch;
                        true
                    } else {
                        false
                    }
                };
                if need_topo {
                    engine.handle_topology_change();
                    let _ = app_handle.emit("aurawall://state-changed", engine.snapshot());
                    continue;
                }

                let (monitors, threshold) = {
                    let guard = engine.inner.lock();
                    (
                        guard.monitors.clone(),
                        guard.config.system.occlusion_threshold_percent,
                    )
                };

                let locked = is_session_locked();
                let battery = is_running_on_battery();
                let occ_map = if locked {
                    monitors
                        .iter()
                        .map(|m| (m.id.clone(), (true, 100u8)))
                        .collect()
                } else {
                    evaluate_monitors_occlusion(&monitors, threshold)
                };

                let mut state_flipped = false;
                {
                    let mut guard = engine.inner.lock();
                    if guard.session_locked != locked || guard.on_battery != battery {
                        state_flipped = true;
                    }
                    for (mid, (is_occ, _)) in &occ_map {
                        let prev_occ = guard.occlusion_map.get(mid).map(|v| v.0).unwrap_or(false);
                        if prev_occ != *is_occ {
                            state_flipped = true;
                        }
                    }

                    guard.session_locked = locked;
                    guard.on_battery = battery;
                    guard.occlusion_map = occ_map;

                    let sys = guard.config.system.clone();
                    let manual = guard.manual_paused;
                    let mon_cfgs = guard.config.monitors.clone();
                    let occ_ref = guard.occlusion_map.clone();

                    for (mid, sess) in &guard.sessions {
                        let mon_occ = occ_ref.get(mid).map(|v| v.0).unwrap_or(false);
                        let mon_pause_occ = mon_cfgs
                            .get(mid)
                            .map(|c| c.pause_on_occlusion)
                            .unwrap_or(true);
                        let should_pause = manual
                            || (sys.pause_on_lock && locked)
                            || (sys.pause_on_battery && battery)
                            || (sys.global_occlusion_enabled && mon_pause_occ && mon_occ);

                        if sess.is_paused() != should_pause {
                            sess.set_paused(should_pause);
                            state_flipped = true;
                        }
                    }
                }

                if state_flipped {
                    let _ = app_handle.emit("aurawall://state-changed", engine.snapshot());
                }
            })
            .ok();
    }

    pub fn snapshot(&self) -> AppStateSnapshot {
        // Pre-populate missing thumbnails outside lock to avoid holding lock during file decoding
        let missing_thumbs: Vec<(String, WallpaperKind)> = {
            let guard = self.inner.lock();
            let mut list = Vec::new();
            for cfg in guard.config.monitors.values() {
                if !guard.thumb_cache.contains_key(&cfg.path) && Path::new(&cfg.path).exists() {
                    list.push((cfg.path.clone(), cfg.kind));
                }
            }
            for item in &guard.config.library {
                if !guard.thumb_cache.contains_key(&item.path) && Path::new(&item.path).exists() {
                    list.push((item.path.clone(), item.kind));
                }
            }
            list
        };

        if !missing_thumbs.is_empty() {
            let mut generated = Vec::new();
            for (p, k) in missing_thumbs {
                if let Some(url) = ensure_thumbnail_data_url(Path::new(&p), k) {
                    generated.push((p, url));
                }
            }
            if !generated.is_empty() {
                let mut guard = self.inner.lock();
                for (p, url) in generated {
                    guard.thumb_cache.insert(p, url);
                }
            }
        }

        let guard = self.inner.lock();
        let connected_ids: Vec<String> = guard.monitors.iter().map(|m| m.id.clone()).collect();
        let needs_setup = guard.config.needs_initial_setup(&connected_ids);

        let detected_mode = guard
            .sessions
            .values()
            .next()
            .map(|s| s.mount_mode())
            .unwrap_or_else(detect_desktop_mode);

        let monitor_statuses: Vec<MonitorRuntimeStatus> = guard
            .monitors
            .iter()
            .map(|mon| {
                let cfg = guard.config.monitors.get(&mon.id).cloned();
                let (is_occluded, occlusion_percent) = guard
                    .occlusion_map
                    .get(&mon.id)
                    .copied()
                    .unwrap_or((false, 0));

                let mut thumb = None;
                let mut err_msg = None;

                let playback_state = match &cfg {
                    None => "unconfigured".to_string(),
                    Some(c) => {
                        thumb = guard.thumb_cache.get(&c.path).cloned();
                        if !Path::new(&c.path).exists() {
                            err_msg = Some("壁纸源文件已被移动或删除".to_string());
                            "error".to_string()
                        } else if c.kind == WallpaperKind::Image {
                            "static".to_string()
                        } else if let Some(sess) = guard.sessions.get(&mon.id) {
                            if let Some(e) = sess.last_error() {
                                err_msg = Some(e);
                                "error".to_string()
                            } else if guard.manual_paused {
                                "paused_manual".to_string()
                            } else if (guard.config.system.pause_on_lock && guard.session_locked)
                                || (guard.config.system.pause_on_battery && guard.on_battery)
                            {
                                "paused_system".to_string()
                            } else if guard.config.system.global_occlusion_enabled
                                && c.pause_on_occlusion
                                && is_occluded
                            {
                                "paused_occluded".to_string()
                            } else {
                                "playing".to_string()
                            }
                        } else {
                            "error".to_string()
                        }
                    }
                };

                MonitorRuntimeStatus {
                    monitor: mon.clone(),
                    wallpaper: cfg,
                    thumbnail_data_url: thumb,
                    playback_state,
                    is_occluded,
                    occlusion_percent,
                    error_message: err_msg,
                }
            })
            .collect();

        let library_views: Vec<LibraryItemView> = guard
            .config
            .library
            .iter()
            .map(|item| {
                let exists = Path::new(&item.path).exists();
                let thumbnail_data_url = guard.thumb_cache.get(&item.path).cloned();
                LibraryItemView {
                    id: item.id.clone(),
                    path: item.path.clone(),
                    name: item.name.clone(),
                    kind: item.kind,
                    added_at_ms: item.added_at_ms,
                    exists,
                    thumbnail_data_url,
                }
            })
            .collect();

        AppStateSnapshot {
            first_run: guard.config.first_run,
            needs_setup,
            manual_paused: guard.manual_paused,
            global_muted: guard.global_muted,
            on_battery: guard.on_battery,
            session_locked: guard.session_locked,
            desktop_mode_label: detected_mode.label().to_string(),
            config_dir: AppConfig::config_dir().to_string_lossy().to_string(),
            cache_dir: AppConfig::cache_dir().to_string_lossy().to_string(),
            active_dynamic_count: guard.sessions.len(),
            monitors: monitor_statuses,
            library: library_views,
            system: guard.config.system.clone(),
        }
    }
}
