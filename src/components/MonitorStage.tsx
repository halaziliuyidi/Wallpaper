import React, { useMemo } from "react";
import {
  Film,
  Image as ImageIcon,
  Monitor,
  PauseCircle,
  Play,
  RefreshCw,
  Sparkles,
  Volume2,
  VolumeX,
  AlertTriangle,
} from "lucide-react";
import type { MonitorRuntimeStatus } from "../types";

interface MonitorStageProps {
  monitors: MonitorRuntimeStatus[];
  selectedMonitorId: string;
  globalMuted: boolean;
  refreshing: boolean;
  onSelectMonitor: (id: string) => void;
  onRefreshMonitors: () => void;
}

export const MonitorStage: React.FC<MonitorStageProps> = ({
  monitors,
  selectedMonitorId,
  globalMuted,
  refreshing,
  onSelectMonitor,
  onRefreshMonitors,
}) => {
  // Compute scaled layout inside a 640x185 virtual stage box while preserving real monitor topology
  const layout = useMemo(() => {
    if (monitors.length === 0) return [];

    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;

    for (const item of monitors) {
      const m = item.monitor;
      minX = Math.min(minX, m.x);
      minY = Math.min(minY, m.y);
      maxX = Math.max(maxX, m.x + m.width);
      maxY = Math.max(maxY, m.y + m.height);
    }

    const totalW = Math.max(maxX - minX, 1);
    const totalH = Math.max(maxY - minY, 1);

    const stageW = monitors.length === 1 ? 300 : 620;
    const stageH = 168;
    const scale = Math.min(stageW / totalW, stageH / totalH);

    const scaledW = totalW * scale;
    const scaledH = totalH * scale;
    const offsetX = (660 - scaledW) / 2;
    const offsetY = (188 - scaledH) / 2;

    return monitors.map((item) => {
      const m = item.monitor;
      const gap = monitors.length > 1 ? 5 : 0;
      const left = offsetX + (m.x - minX) * scale + gap / 2;
      const top = offsetY + (m.y - minY) * scale + gap / 2;
      const width = Math.max(120, m.width * scale - gap);
      const height = Math.max(76, m.height * scale - gap);

      return {
        item,
        style: {
          left: `${left}px`,
          top: `${top}px`,
          width: `${width}px`,
          height: `${height}px`,
        },
      };
    });
  }, [monitors]);

  const renderBadge = (status: MonitorRuntimeStatus) => {
    switch (status.playbackState) {
      case "playing":
        return (
          <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/90 px-2 py-0.5 text-[11px] font-medium text-white shadow-xs backdrop-blur-xs">
            <Play className="h-2.5 w-2.5 fill-current" />
            播放中
          </span>
        );
      case "paused_occluded":
        return (
          <span className="inline-flex items-center gap-1 rounded-full bg-amber-500/95 px-2 py-0.5 text-[11px] font-medium text-white shadow-xs backdrop-blur-xs">
            <PauseCircle className="h-3 w-3" />
            遮挡已暂停
          </span>
        );
      case "paused_manual":
        return (
          <span className="inline-flex items-center gap-1 rounded-full bg-slate-700/90 px-2 py-0.5 text-[11px] font-medium text-white shadow-xs">
            <PauseCircle className="h-3 w-3" />
            已暂停
          </span>
        );
      case "paused_system":
        return (
          <span className="inline-flex items-center gap-1 rounded-full bg-indigo-600/90 px-2 py-0.5 text-[11px] font-medium text-white shadow-xs">
            <PauseCircle className="h-3 w-3" />
            省电暂停
          </span>
        );
      case "static":
        return (
          <span className="inline-flex items-center gap-1 rounded-full bg-sky-600/90 px-2 py-0.5 text-[11px] font-medium text-white shadow-xs backdrop-blur-xs">
            <ImageIcon className="h-2.5 w-2.5" />
            静态壁纸
          </span>
        );
      case "error":
        return (
          <span className="inline-flex items-center gap-1 rounded-full bg-rose-600/95 px-2 py-0.5 text-[11px] font-medium text-white shadow-xs">
            <AlertTriangle className="h-3 w-3" />
            文件异常
          </span>
        );
      default:
        return (
          <span className="inline-flex items-center gap-1 rounded-full bg-slate-200/90 px-2 py-0.5 text-[11px] font-medium text-slate-600">
            待设置
          </span>
        );
    }
  };

  return (
    <section className="rounded-2xl border border-slate-200/90 bg-white p-4 shadow-[0_2px_12px_-4px_rgba(15,23,42,0.05)]">
      <div className="mb-3 flex items-center justify-between">
        <div className="flex items-center gap-2">
          <div className="flex h-7 w-7 items-center justify-center rounded-lg bg-blue-50 text-blue-600">
            <Monitor className="h-4 w-4" />
          </div>
          <div>
            <h2 className="text-sm font-semibold text-slate-800">
              多屏幕桌面拓扑
              <span className="ml-2 rounded-md bg-slate-100 px-1.5 py-0.5 text-xs font-normal text-slate-500">
                已识别 {monitors.length} 块屏幕
              </span>
            </h2>
          </div>
        </div>

        <button
          type="button"
          onClick={onRefreshMonitors}
          disabled={refreshing}
          className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-slate-50/80 px-2.5 py-1.5 text-xs font-medium text-slate-600 transition hover:border-slate-300 hover:bg-slate-100 hover:text-slate-800 cursor-pointer disabled:opacity-50"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${refreshing ? "animate-spin" : ""}`} />
          刷新屏幕
        </button>
      </div>

      {/* Interactive Light Grid Canvas */}
      <div
        className="relative mx-auto h-[196px] w-full overflow-hidden rounded-xl border border-slate-200/70 bg-[#F8FAFC]"
        style={{
          backgroundImage:
            "radial-gradient(#CBD5E1 1px, transparent 1px)",
          backgroundSize: "16px 16px",
        }}
      >
        <div className="relative mx-auto h-full w-[660px] max-w-full">
          {layout.map(({ item, style }) => {
            const { monitor, wallpaper, thumbnailDataUrl } = item;
            const isSelected = monitor.id === selectedMonitorId;
            const isVideo = wallpaper?.kind === "video";
            const audioActive = isVideo && wallpaper?.audioEnabled && !globalMuted;

            return (
              <button
                key={monitor.id}
                type="button"
                style={style}
                onClick={() => onSelectMonitor(monitor.id)}
                className={`group absolute flex flex-col justify-between overflow-hidden rounded-xl border-2 text-left transition-all duration-150 cursor-pointer ${
                  isSelected
                    ? "z-20 border-blue-600 ring-4 ring-blue-500/15 shadow-lg scale-[1.01]"
                    : "z-10 border-slate-300/90 hover:border-blue-400 shadow-sm hover:shadow-md"
                }`}
              >
                {/* Wallpaper Preview Background */}
                {thumbnailDataUrl ? (
                  <img
                    src={thumbnailDataUrl}
                    alt={monitor.name}
                    className="absolute inset-0 h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.03]"
                    draggable={false}
                  />
                ) : (
                  <div className="absolute inset-0 bg-gradient-to-br from-slate-100 via-blue-50/60 to-indigo-50/70" />
                )}

                {/* Subtle top/bottom legibility gradient */}
                <div
                  className={`absolute inset-0 ${
                    thumbnailDataUrl
                      ? "bg-gradient-to-b from-slate-900/45 via-transparent to-slate-900/65"
                      : "bg-transparent"
                  }`}
                />

                {/* Top row: Screen index + status badge */}
                <div className="relative z-10 flex w-full items-center justify-between p-2">
                  <div className="flex items-center gap-1.5">
                    <span
                      className={`inline-flex items-center rounded-md px-1.5 py-0.5 text-[11px] font-semibold ${
                        isSelected
                          ? "bg-blue-600 text-white shadow-xs"
                          : thumbnailDataUrl
                          ? "bg-black/55 text-white backdrop-blur-xs"
                          : "bg-white/90 text-slate-700 border border-slate-200/80"
                      }`}
                    >
                      #{monitor.index + 1}
                      {monitor.isPrimary ? " 主屏" : ""}
                    </span>
                    {isVideo && (
                      <span className="inline-flex items-center gap-0.5 rounded-md bg-black/50 px-1.5 py-0.5 text-[10px] text-white backdrop-blur-xs">
                        {audioActive ? (
                          <>
                            <Volume2 className="h-2.5 w-2.5 text-blue-300" />
                            {wallpaper.volume}%
                          </>
                        ) : (
                          <VolumeX className="h-2.5 w-2.5 text-slate-300" />
                        )}
                      </span>
                    )}
                  </div>
                  {renderBadge(item)}
                </div>

                {/* Center empty prompt when unconfigured */}
                {!wallpaper && (
                  <div className="relative z-10 flex flex-col items-center justify-center text-slate-400">
                    <Sparkles className="mb-1 h-4 w-4 text-blue-400" />
                    <span className="text-[11px] font-medium text-slate-500">
                      点击配置壁纸
                    </span>
                  </div>
                )}

                {/* Bottom row: Resolution & Model */}
                <div className="relative z-10 flex w-full items-center justify-between px-2.5 py-1.5">
                  <span
                    className={`truncate text-[11px] font-medium ${
                      thumbnailDataUrl ? "text-white/95" : "text-slate-600"
                    }`}
                  >
                    {monitor.modelName}
                  </span>
                  <span
                    className={`ml-2 shrink-0 inline-flex items-center gap-1 text-[10px] font-mono ${
                      thumbnailDataUrl ? "text-white/85" : "text-slate-500"
                    }`}
                  >
                    {wallpaper?.kind === "video" && <Film className="h-2.5 w-2.5" />}
                    {monitor.width}×{monitor.height}
                  </span>
                </div>
              </button>
            );
          })}
        </div>

        {monitors.length === 1 && (
          <div className="pointer-events-none absolute right-3 bottom-2.5 rounded-lg border border-slate-200/80 bg-white/90 px-2.5 py-1 text-[11px] text-slate-500 shadow-2xs">
            接入更多显示器时自动识别，支持每屏独立壁纸与音频
          </div>
        )}
      </div>
    </section>
  );
};
