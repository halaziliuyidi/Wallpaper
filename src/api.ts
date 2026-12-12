import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type { AppStateSnapshot, FitMode, SystemSettings } from "./types";

export const SUPPORTED_EXTENSIONS = [
  "mp4",
  "webm",
  "mkv",
  "mov",
  "avi",
  "m4v",
  "wmv",
  "png",
  "jpg",
  "jpeg",
  "webp",
  "bmp",
  "gif",
];

export async function pickWallpaperFile(): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: false,
    title: "选择壁纸（支持视频与图片）",
    filters: [
      {
        name: "所有支持的壁纸 (视频 & 图片)",
        extensions: SUPPORTED_EXTENSIONS,
      },
      {
        name: "视频壁纸",
        extensions: ["mp4", "webm", "mkv", "mov", "avi", "m4v", "wmv"],
      },
      {
        name: "图片与动图",
        extensions: ["png", "jpg", "jpeg", "webp", "bmp", "gif"],
      },
    ],
  });
  if (typeof selected === "string" && selected.trim().length > 0) {
    return selected;
  }
  return null;
}

export function getAppState(): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("get_app_state");
}

export function setMonitorWallpaper(
  monitorId: string,
  filePath: string,
  applyToAll = false
): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("set_monitor_wallpaper", {
    payload: {
      monitorId,
      filePath,
      applyToAll,
    },
  });
}

export function updateMonitorOptions(params: {
  monitorId: string;
  fitMode?: FitMode;
  audioEnabled?: boolean;
  volume?: number;
  pauseOnOcclusion?: boolean;
}): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("update_monitor_options", {
    payload: params,
  });
}

export function clearMonitorWallpaper(monitorId: string): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("clear_monitor_wallpaper", { monitorId });
}

export function removeLibraryItem(itemId: string): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("remove_library_item", { itemId });
}

export function updateSystemSettings(settings: SystemSettings): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("update_system_settings", { settings });
}

export function setManualPaused(paused: boolean): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("set_manual_paused", { paused });
}

export function setGlobalMuted(muted: boolean): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("set_global_muted", { muted });
}

export function refreshMonitors(): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("refresh_monitors");
}

export function clearCache(): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("clear_cache");
}

export function openFolderInExplorer(path: string): Promise<void> {
  return invoke<void>("open_folder_in_explorer", { path });
}
