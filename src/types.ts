export type WallpaperKind = "image" | "gif" | "video";

export type FitMode = "fill" | "fit" | "stretch" | "center";

export type CloseAction = "minimize_to_tray" | "exit_app";

export type PlaybackState =
  | "unconfigured"
  | "static"
  | "playing"
  | "paused_occluded"
  | "paused_manual"
  | "paused_system"
  | "error";

export interface MonitorInfo {
  id: string;
  index: number;
  name: string;
  deviceName: string;
  modelName: string;
  x: number;
  y: number;
  width: number;
  height: number;
  workX: number;
  workY: number;
  workWidth: number;
  workHeight: number;
  isPrimary: boolean;
}

export interface MonitorWallpaperConfig {
  monitorId: string;
  path: string;
  kind: WallpaperKind;
  fitMode: FitMode;
  audioEnabled: boolean;
  volume: number;
  pauseOnOcclusion: boolean;
}

export interface MonitorRuntimeStatus {
  monitor: MonitorInfo;
  wallpaper: MonitorWallpaperConfig | null;
  thumbnailDataUrl: string | null;
  playbackState: PlaybackState;
  isOccluded: boolean;
  occlusionPercent: number;
  errorMessage: string | null;
}

export interface LibraryItemView {
  id: string;
  path: string;
  name: string;
  kind: WallpaperKind;
  addedAtMs: number;
  exists: boolean;
  thumbnailDataUrl: string | null;
}

export interface SystemSettings {
  autostart: boolean;
  startMinimized: boolean;
  closeAction: CloseAction;
  globalOcclusionEnabled: boolean;
  occlusionThresholdPercent: number;
  pauseOnBattery: boolean;
  pauseOnLock: boolean;
  targetFps: number;
  restoreWallpaperOnExit: boolean;
}

export interface AppStateSnapshot {
  firstRun: boolean;
  needsSetup: boolean;
  manualPaused: boolean;
  globalMuted: boolean;
  onBattery: boolean;
  sessionLocked: boolean;
  desktopModeLabel: string;
  configDir: string;
  cacheDir: string;
  activeDynamicCount: number;
  monitors: MonitorRuntimeStatus[];
  library: LibraryItemView[];
  system: SystemSettings;
}
