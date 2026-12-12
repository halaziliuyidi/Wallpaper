import React, { useEffect, useRef, useState } from "react";
import {
  Copy,
  EyeOff,
  Film,
  FolderOpen,
  Image as ImageIcon,
  Maximize2,
  Sparkles,
  Trash2,
  Volume1,
  Volume2,
  VolumeX,
} from "lucide-react";
import type { FitMode, MonitorRuntimeStatus, SystemSettings } from "../types";
import { Switch } from "./Switch";

interface MonitorConfigPanelProps {
  status: MonitorRuntimeStatus | undefined;
  monitorCount: number;
  system: SystemSettings;
  globalMuted: boolean;
  busy: boolean;
  onChooseFile: (applyToAll?: boolean) => void;
  onApplyCurrentToAll: () => void;
  onClearWallpaper: () => void;
  onUpdateOptions: (opts: {
    fitMode?: FitMode;
    audioEnabled?: boolean;
    volume?: number;
    pauseOnOcclusion?: boolean;
  }) => void;
}

const FIT_OPTIONS: { value: FitMode; label: string; desc: string }[] = [
  { value: "fill", label: "填充", desc: "等比裁切铺满屏幕（推荐）" },
  { value: "fit", label: "适应", desc: "完整显示画面，留黑边" },
  { value: "stretch", label: "拉伸", desc: "拉伸填满整个屏幕" },
  { value: "center", label: "居中", desc: "保持原始像素居中" },
];

export const MonitorConfigPanel: React.FC<MonitorConfigPanelProps> = ({
  status,
  monitorCount,
  system,
  globalMuted,
  busy,
  onChooseFile,
  onApplyCurrentToAll,
  onClearWallpaper,
  onUpdateOptions,
}) => {
  const wallpaper = status?.wallpaper ?? null;
  const [localVolume, setLocalVolume] = useState<number>(wallpaper?.volume ?? 65);
  const volumeTimerRef = useRef<number | null>(null);

  useEffect(() => {
    setLocalVolume(wallpaper?.volume ?? 65);
  }, [status?.monitor.id, wallpaper?.volume]);

  if (!status) {
    return (
      <div className="rounded-2xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-500">
        未检测到显示器，请点击「刷新屏幕」重试。
      </div>
    );
  }

  const { monitor, thumbnailDataUrl, isOccluded, occlusionPercent, errorMessage } = status;
  const isVideo = wallpaper?.kind === "video";
  const isGif = wallpaper?.kind === "gif";
  const isDynamic = isVideo || isGif;
  const fileName = wallpaper
    ? wallpaper.path.split(/[\\/]/).pop() || wallpaper.path
    : "尚未设置壁纸";

  const handleVolumeSliderChange = (val: number) => {
    setLocalVolume(val);
    if (volumeTimerRef.current !== null) {
      window.clearTimeout(volumeTimerRef.current);
    }
    volumeTimerRef.current = window.setTimeout(() => {
      onUpdateOptions({ volume: val });
    }, 45);
  };

  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
      {/* Left Card: Wallpaper Source & Scaling */}
      <div className="flex flex-col justify-between rounded-2xl border border-slate-200/90 bg-white p-5 shadow-[0_2px_12px_-4px_rgba(15,23,42,0.05)] lg:col-span-7">
        <div>
          <div className="mb-4 flex items-center justify-between">
            <div>
              <div className="flex items-center gap-2">
                <span className="rounded-md bg-blue-50 px-2 py-0.5 text-xs font-semibold text-blue-700">
                  当前配置屏幕
                </span>
                <h3 className="text-base font-semibold text-slate-800">
                  {monitor.name}
                </h3>
              </div>
              <p className="mt-0.5 text-xs text-slate-500">
                型号：{monitor.modelName} · 分辨率 {monitor.width} × {monitor.height}
              </p>
            </div>

            {wallpaper && (
              <button
                type="button"
                disabled={busy}
                onClick={onClearWallpaper}
                title="移除当前屏幕壁纸"
                className="inline-flex items-center gap-1 rounded-lg border border-slate-200 px-2.5 py-1.5 text-xs font-medium text-slate-500 transition hover:border-rose-200 hover:bg-rose-50 hover:text-rose-600 cursor-pointer disabled:opacity-50"
              >
                <Trash2 className="h-3.5 w-3.5" />
                清除
              </button>
            )}
          </div>

          {/* Current File Card */}
          <div className="flex items-center gap-3.5 rounded-xl border border-slate-200/80 bg-slate-50/70 p-3">
            <div className="relative h-16 w-28 shrink-0 overflow-hidden rounded-lg border border-slate-200 bg-slate-200/60">
              {thumbnailDataUrl ? (
                <img
                  src={thumbnailDataUrl}
                  alt={fileName}
                  className="h-full w-full object-cover"
                />
              ) : (
                <div className="flex h-full w-full items-center justify-center text-slate-400">
                  <Sparkles className="h-5 w-5" />
                </div>
              )}
              {wallpaper && (
                <span className="absolute bottom-1 left-1 rounded bg-slate-900/75 px-1.5 py-0.5 text-[10px] font-medium text-white backdrop-blur-xs">
                  {isVideo ? "视频" : isGif ? "GIF 动图" : "图片"}
                </span>
              )}
            </div>

            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-1.5">
                {isVideo ? (
                  <Film className="h-3.5 w-3.5 shrink-0 text-blue-600" />
                ) : (
                  <ImageIcon className="h-3.5 w-3.5 shrink-0 text-sky-600" />
                )}
                <p className="truncate text-sm font-semibold text-slate-800">
                  {fileName}
                </p>
              </div>
              <p className="mt-1 truncate text-xs text-slate-500">
                {wallpaper
                  ? wallpaper.path
                  : "支持 MP4 / WebM / MKV / MOV 视频与 PNG / JPG / WebP / GIF 图片（可直接拖入窗口）"}
              </p>
              {errorMessage && (
                <p className="mt-1 text-xs font-medium text-rose-600">{errorMessage}</p>
              )}
            </div>
          </div>

          {/* Action Buttons */}
          <div className="mt-3.5 flex flex-wrap items-center gap-2.5">
            <button
              type="button"
              disabled={busy}
              onClick={() => onChooseFile(false)}
              className="inline-flex flex-1 items-center justify-center gap-2 rounded-xl bg-blue-600 px-4 py-2.5 text-sm font-medium text-white shadow-xs transition hover:bg-blue-700 active:scale-[0.99] cursor-pointer disabled:opacity-50"
            >
              <FolderOpen className="h-4 w-4" />
              {wallpaper ? "更换此屏幕壁纸" : "选择图片或视频壁纸"}
            </button>

            {monitorCount > 1 && wallpaper && (
              <button
                type="button"
                disabled={busy}
                onClick={onApplyCurrentToAll}
                className="inline-flex items-center justify-center gap-1.5 rounded-xl border border-slate-200 bg-white px-3.5 py-2.5 text-xs font-medium text-slate-700 transition hover:border-blue-300 hover:bg-blue-50/50 hover:text-blue-700 cursor-pointer disabled:opacity-50"
              >
                <Copy className="h-3.5 w-3.5" />
                同步到所有屏幕
              </button>
            )}
          </div>
        </div>

        {/* Fit Mode Selector */}
        <div className="mt-5 border-t border-slate-100 pt-4">
          <div className="mb-2 flex items-center justify-between">
            <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-slate-700">
              <Maximize2 className="h-3.5 w-3.5 text-slate-400" />
              画面缩放模式
            </span>
            <span className="text-[11px] text-slate-400">
              {FIT_OPTIONS.find((f) => f.value === (wallpaper?.fitMode ?? "fill"))?.desc}
            </span>
          </div>

          <div className="grid grid-cols-4 gap-2">
            {FIT_OPTIONS.map((opt) => {
              const active = (wallpaper?.fitMode ?? "fill") === opt.value;
              return (
                <button
                  key={opt.value}
                  type="button"
                  disabled={!wallpaper || busy}
                  onClick={() => onUpdateOptions({ fitMode: opt.value })}
                  className={`rounded-xl border px-3 py-2 text-xs font-medium transition cursor-pointer disabled:cursor-not-allowed disabled:opacity-45 ${
                    active
                      ? "border-blue-600 bg-blue-50/80 text-blue-700 shadow-2xs"
                      : "border-slate-200 bg-slate-50/60 text-slate-600 hover:border-slate-300 hover:bg-slate-100"
                  }`}
                >
                  {opt.label}
                </button>
              );
            })}
          </div>
        </div>
      </div>

      {/* Right Card: Audio & Occlusion Pause Controls */}
      <div className="flex flex-col justify-between rounded-2xl border border-slate-200/90 bg-white p-5 shadow-[0_2px_12px_-4px_rgba(15,23,42,0.05)] lg:col-span-5">
        <div className="space-y-5">
          <div>
            <h3 className="text-sm font-semibold text-slate-800">
              声音与智能暂停控制
            </h3>
            <p className="mt-0.5 text-xs text-slate-500">
              针对「{monitor.name}」的独立音频与遮挡节能策略
            </p>
          </div>

          {/* 1. Music / Audio Enable Switch */}
          <div
            className={`rounded-xl border p-3.5 transition ${
              isVideo
                ? "border-slate-200/90 bg-slate-50/60"
                : "border-slate-100 bg-slate-50/40 opacity-60"
            }`}
          >
            <div className="flex items-center justify-between gap-3">
              <div className="flex items-center gap-2.5">
                <div
                  className={`flex h-8 w-8 items-center justify-center rounded-lg ${
                    isVideo && wallpaper?.audioEnabled && !globalMuted
                      ? "bg-blue-100 text-blue-600"
                      : "bg-slate-200/70 text-slate-500"
                  }`}
                >
                  {isVideo && wallpaper?.audioEnabled && !globalMuted ? (
                    <Volume2 className="h-4 w-4" />
                  ) : (
                    <VolumeX className="h-4 w-4" />
                  )}
                </div>
                <div>
                  <div className="text-sm font-medium text-slate-800">
                    开启视频背景音乐
                  </div>
                  <div className="text-[11px] text-slate-500">
                    {!wallpaper
                      ? "选择视频壁纸后可开启原声音乐"
                      : !isVideo
                      ? "当前为图片壁纸，不包含音频轨道"
                      : globalMuted
                      ? "当前已开启全局静音（可在左下角解除）"
                      : wallpaper.audioEnabled
                      ? "正在播放此屏幕视频音频"
                      : "已静音播放"}
                  </div>
                </div>
              </div>

              <Switch
                checked={Boolean(isVideo && wallpaper?.audioEnabled)}
                disabled={!isVideo}
                ariaLabel="开启视频背景音乐"
                onChange={(checked) => onUpdateOptions({ audioEnabled: checked })}
              />
            </div>

            {/* 2. Audio Volume Slider */}
            <div className="mt-4 border-t border-slate-200/70 pt-3">
              <div className="mb-2 flex items-center justify-between text-xs">
                <span className="inline-flex items-center gap-1 font-medium text-slate-700">
                  <Volume1 className="h-3.5 w-3.5 text-slate-400" />
                  音量大小调节
                </span>
                <span className="rounded-md bg-white px-2 py-0.5 font-mono text-xs font-semibold text-blue-600 border border-slate-200/80">
                  {localVolume}%
                </span>
              </div>
              <input
                type="range"
                min={0}
                max={100}
                step={1}
                disabled={!isVideo || !wallpaper?.audioEnabled}
                value={localVolume}
                onChange={(e) => handleVolumeSliderChange(Number(e.target.value))}
                className="aura-slider w-full"
              />
            </div>
          </div>

          {/* 3. Pause When Occluded by Other Programs */}
          <div
            className={`rounded-xl border p-3.5 transition ${
              isDynamic
                ? "border-slate-200/90 bg-slate-50/60"
                : "border-slate-100 bg-slate-50/40 opacity-65"
            }`}
          >
            <div className="flex items-center justify-between gap-3">
              <div className="flex items-center gap-2.5">
                <div
                  className={`flex h-8 w-8 items-center justify-center rounded-lg ${
                    isDynamic && wallpaper?.pauseOnOcclusion
                      ? "bg-emerald-100 text-emerald-600"
                      : "bg-slate-200/70 text-slate-500"
                  }`}
                >
                  <EyeOff className="h-4 w-4" />
                </div>
                <div>
                  <div className="text-sm font-medium text-slate-800">
                    被其他程序遮挡时暂停
                  </div>
                  <div className="text-[11px] text-slate-500">
                    窗口最大化或覆盖此屏幕 ≥{system.occlusionThresholdPercent}% 时零占用暂停
                  </div>
                </div>
              </div>

              <Switch
                checked={Boolean(wallpaper?.pauseOnOcclusion ?? true)}
                disabled={!isDynamic || !system.globalOcclusionEnabled}
                ariaLabel="被其他程序遮挡时暂停"
                onChange={(checked) => onUpdateOptions({ pauseOnOcclusion: checked })}
              />
            </div>

            {!system.globalOcclusionEnabled && (
              <p className="mt-2 text-[11px] text-amber-600">
                提示：全局遮挡检测已在「系统设置」中关闭。
              </p>
            )}
          </div>
        </div>

        {/* Live Occlusion Telemetry Pill */}
        <div className="mt-4 flex items-center justify-between rounded-xl bg-slate-100/80 px-3.5 py-2 text-xs text-slate-600">
          <span>当前屏幕窗口遮挡率</span>
          <span
            className={`font-mono font-semibold ${
              isOccluded ? "text-amber-600" : "text-emerald-600"
            }`}
          >
            {occlusionPercent}% {isOccluded ? "(已达暂停阈值)" : "(桌面可见)"}
          </span>
        </div>
      </div>
    </div>
  );
};
