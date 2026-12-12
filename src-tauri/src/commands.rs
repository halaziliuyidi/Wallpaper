use crate::config::{FitMode, SystemSettings};
use crate::engine::{AppStateSnapshot, WallpaperEngine};
use serde::Deserialize;
use tauri::State;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetWallpaperPayload {
    pub monitor_id: String,
    pub file_path: String,
    #[serde(default)]
    pub apply_to_all: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMonitorOptionsPayload {
    pub monitor_id: String,
    pub fit_mode: Option<FitMode>,
    pub audio_enabled: Option<bool>,
    pub volume: Option<u8>,
    pub pause_on_occlusion: Option<bool>,
}

#[tauri::command]
pub async fn get_app_state(engine: State<'_, WallpaperEngine>) -> Result<AppStateSnapshot, String> {
    let eng = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || Ok(eng.snapshot()))
        .await
        .map_err(|e| format!("后台任务失败: {e}"))?
}

#[tauri::command]
pub async fn set_monitor_wallpaper(
    engine: State<'_, WallpaperEngine>,
    payload: SetWallpaperPayload,
) -> Result<AppStateSnapshot, String> {
    let eng = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        eng.set_wallpaper_file(&payload.monitor_id, &payload.file_path, payload.apply_to_all)
    })
    .await
    .map_err(|e| format!("设置壁纸任务失败: {e}"))?
}

#[tauri::command]
pub async fn update_monitor_options(
    engine: State<'_, WallpaperEngine>,
    payload: UpdateMonitorOptionsPayload,
) -> Result<AppStateSnapshot, String> {
    let eng = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        eng.update_monitor_options(
            &payload.monitor_id,
            payload.fit_mode,
            payload.audio_enabled,
            payload.volume,
            payload.pause_on_occlusion,
        )
    })
    .await
    .map_err(|e| format!("更新屏幕配置失败: {e}"))?
}

#[tauri::command]
pub async fn clear_monitor_wallpaper(
    engine: State<'_, WallpaperEngine>,
    monitor_id: String,
) -> Result<AppStateSnapshot, String> {
    let eng = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || eng.clear_monitor_wallpaper(&monitor_id))
        .await
        .map_err(|e| format!("清除屏幕壁纸失败: {e}"))?
}

#[tauri::command]
pub async fn remove_library_item(
    engine: State<'_, WallpaperEngine>,
    item_id: String,
) -> Result<AppStateSnapshot, String> {
    let eng = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || eng.remove_library_item(&item_id))
        .await
        .map_err(|e| format!("移除历史记录失败: {e}"))?
}

#[tauri::command]
pub async fn update_system_settings(
    engine: State<'_, WallpaperEngine>,
    settings: SystemSettings,
) -> Result<AppStateSnapshot, String> {
    let eng = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || eng.update_system_settings(settings))
        .await
        .map_err(|e| format!("保存系统设置失败: {e}"))?
}

#[tauri::command]
pub async fn set_manual_paused(
    engine: State<'_, WallpaperEngine>,
    paused: bool,
) -> Result<AppStateSnapshot, String> {
    Ok(engine.set_manual_paused(paused))
}

#[tauri::command]
pub async fn set_global_muted(
    engine: State<'_, WallpaperEngine>,
    muted: bool,
) -> Result<AppStateSnapshot, String> {
    Ok(engine.set_global_muted(muted))
}

#[tauri::command]
pub async fn refresh_monitors(
    engine: State<'_, WallpaperEngine>,
) -> Result<AppStateSnapshot, String> {
    let eng = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || Ok(eng.refresh_monitors()))
        .await
        .map_err(|e| format!("刷新显示器失败: {e}"))?
}

#[tauri::command]
pub async fn clear_cache(
    engine: State<'_, WallpaperEngine>,
) -> Result<AppStateSnapshot, String> {
    let eng = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || eng.clear_cache())
        .await
        .map_err(|e| format!("清理缓存失败: {e}"))?
}

#[tauri::command]
pub fn open_folder_in_explorer(path: String) -> Result<(), String> {
    std::process::Command::new("explorer")
        .arg(&path)
        .spawn()
        .map_err(|e| format!("打开文件夹失败: {e}"))?;
    Ok(())
}
