use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperKind {
    Image,
    Gif,
    Video,
}

impl WallpaperKind {
    pub fn from_path(path: &Path) -> Option<Self> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())?;
        match ext.as_str() {
            "png" | "jpg" | "jpeg" | "webp" | "bmp" => Some(Self::Image),
            "gif" => Some(Self::Gif),
            "mp4" | "webm" | "mkv" | "mov" | "avi" | "m4v" | "wmv" => Some(Self::Video),
            _ => None,
        }
    }

    pub fn is_dynamic(self) -> bool {
        matches!(self, Self::Video | Self::Gif)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum FitMode {
    #[default]
    Fill,
    Fit,
    Stretch,
    Center,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CloseAction {
    #[default]
    MinimizeToTray,
    ExitApp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorWallpaperConfig {
    pub monitor_id: String,
    pub path: String,
    pub kind: WallpaperKind,
    pub fit_mode: FitMode,
    pub audio_enabled: bool,
    pub volume: u8,
    pub pause_on_occlusion: bool,
}

impl MonitorWallpaperConfig {
    pub fn new(monitor_id: String, path: String, kind: WallpaperKind) -> Self {
        Self {
            monitor_id,
            path,
            kind,
            fit_mode: FitMode::Fill,
            audio_enabled: false,
            volume: 65,
            pause_on_occlusion: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryItem {
    pub id: String,
    pub path: String,
    pub name: String,
    pub kind: WallpaperKind,
    pub added_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSettings {
    pub autostart: bool,
    pub start_minimized: bool,
    pub close_action: CloseAction,
    pub global_occlusion_enabled: bool,
    pub occlusion_threshold_percent: u8,
    pub pause_on_battery: bool,
    pub pause_on_lock: bool,
    pub target_fps: u32,
    pub restore_wallpaper_on_exit: bool,
}

impl Default for SystemSettings {
    fn default() -> Self {
        Self {
            autostart: false,
            start_minimized: false,
            close_action: CloseAction::MinimizeToTray,
            global_occlusion_enabled: true,
            occlusion_threshold_percent: 85,
            pause_on_battery: false,
            pause_on_lock: true,
            target_fps: 60,
            restore_wallpaper_on_exit: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    #[serde(default = "default_true")]
    pub first_run: bool,
    #[serde(default)]
    pub monitors: BTreeMap<String, MonitorWallpaperConfig>,
    #[serde(default)]
    pub library: Vec<LibraryItem>,
    #[serde(default)]
    pub system: SystemSettings,
}

fn default_true() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            first_run: true,
            monitors: BTreeMap::new(),
            library: Vec::new(),
            system: SystemSettings::default(),
        }
    }
}

impl AppConfig {
    pub fn config_dir() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        let dir = base.join("AuraWall");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn data_dir() -> PathBuf {
        let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
        let dir = base.join("AuraWall");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn cache_dir() -> PathBuf {
        let dir = Self::data_dir().join("cache");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn thumbs_dir() -> PathBuf {
        let dir = Self::data_dir().join("thumbs");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn config_file_path() -> PathBuf {
        Self::config_dir().join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_file_path();
        let mut cfg = if path.exists() {
            fs::read_to_string(&path)
                .ok()
                .and_then(|s| serde_json::from_str::<AppConfig>(&s).ok())
                .unwrap_or_default()
        } else {
            AppConfig::default()
        };

        // Sync autostart flag with actual Windows registry state
        cfg.system.autostart = crate::autostart::is_autostart_enabled();
        cfg.system.occlusion_threshold_percent =
            cfg.system.occlusion_threshold_percent.clamp(50, 100);
        if cfg.system.target_fps != 30 && cfg.system.target_fps != 60 && cfg.system.target_fps != 120
        {
            cfg.system.target_fps = 60;
        }
        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_file_path();
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("序列化配置失败: {e}"))?;
        fs::write(&path, json).map_err(|e| format!("保存配置文件失败: {e}"))?;
        Ok(())
    }

    /// 判断当前连接的屏幕中是否至少有一块屏幕配置了真实存在的有效壁纸文件
    pub fn has_configured_wallpaper(&self, connected_monitor_ids: &[String]) -> bool {
        if self.monitors.is_empty() {
            return false;
        }
        for mid in connected_monitor_ids {
            if let Some(mcfg) = self.monitors.get(mid) {
                if !mcfg.path.is_empty() && Path::new(&mcfg.path).exists() {
                    return true;
                }
            }
        }
        false
    }

    /// 是否应当在启动时强制弹出设置窗口（首次打开，或没有任何已连接屏幕配置有效壁纸）
    pub fn needs_initial_setup(&self, connected_monitor_ids: &[String]) -> bool {
        self.first_run || !self.has_configured_wallpaper(connected_monitor_ids)
    }

    pub fn upsert_library_item(&mut self, path: &str, kind: WallpaperKind) -> LibraryItem {
        let normalized = path.to_string();
        let id = hash_path_id(&normalized);
        let name = Path::new(&normalized)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("未命名壁纸")
            .to_string();
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        self.library.retain(|item| item.id != id && item.path != normalized);
        let item = LibraryItem {
            id,
            path: normalized,
            name,
            kind,
            added_at_ms: now_ms,
        };
        self.library.insert(0, item.clone());
        if self.library.len() > 60 {
            self.library.truncate(60);
        }
        item
    }
}

pub fn hash_path_id(path: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(path.to_lowercase().as_bytes());
    let digest = hasher.finalize();
    digest[..8].iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_detection_works() {
        assert_eq!(
            WallpaperKind::from_path(Path::new("C:\\wall\\ocean.MP4")),
            Some(WallpaperKind::Video)
        );
        assert_eq!(
            WallpaperKind::from_path(Path::new("D:\\pics\\hill.webp")),
            Some(WallpaperKind::Image)
        );
        assert_eq!(
            WallpaperKind::from_path(Path::new("E:\\anim\\cat.gif")),
            Some(WallpaperKind::Gif)
        );
        assert_eq!(
            WallpaperKind::from_path(Path::new("C:\\doc\\readme.txt")),
            None
        );
    }

    #[test]
    fn needs_initial_setup_when_empty_or_first_run() {
        let cfg = AppConfig::default();
        assert!(cfg.needs_initial_setup(&["win-DISPLAY1".to_string()]));
    }
}
