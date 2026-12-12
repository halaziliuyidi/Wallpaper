import React, { useMemo, useState } from "react";
import {
  Copy,
  Film,
  FolderPlus,
  Image as ImageIcon,
  MonitorCheck,
  Sparkles,
  Trash2,
} from "lucide-react";
import type { LibraryItemView, MonitorRuntimeStatus } from "../types";

interface LibraryViewProps {
  library: LibraryItemView[];
  monitors: MonitorRuntimeStatus[];
  selectedMonitorId: string;
  busy: boolean;
  onAddNewWallpaper: () => void;
  onApplyItem: (filePath: string, monitorId: string, applyToAll: boolean) => void;
  onRemoveItem: (itemId: string) => void;
}

export const LibraryView: React.FC<LibraryViewProps> = ({
  library,
  monitors,
  selectedMonitorId,
  busy,
  onAddNewWallpaper,
  onApplyItem,
  onRemoveItem,
}) => {
  const [filter, setFilter] = useState<"all" | "video" | "image">("all");
  const selectedMonitor = monitors.find((m) => m.monitor.id === selectedMonitorId)?.monitor
    ?? monitors[0]?.monitor;

  const filtered = useMemo(() => {
    return library.filter((item) => {
      if (filter === "video") return item.kind === "video";
      if (filter === "image") return item.kind === "image" || item.kind === "gif";
      return true;
    });
  }, [library, filter]);

  return (
    <div className="space-y-4">
      {/* Header Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-slate-200/90 bg-white p-4 shadow-[0_2px_12px_-4px_rgba(15,23,42,0.05)]">
        <div className="flex items-center gap-2">
          {(
            [
              { key: "all", label: `全部 (${library.length})` },
              {
                key: "video",
                label: `视频 (${library.filter((i) => i.kind === "video").length})`,
              },
              {
                key: "image",
                label: `图片 (${library.filter((i) => i.kind !== "video").length})`,
              },
            ] as const
          ).map((tab) => (
            <button
              key={tab.key}
              type="button"
              onClick={() => setFilter(tab.key)}
              className={`rounded-xl px-3.5 py-1.5 text-xs font-medium transition cursor-pointer ${
                filter === tab.key
                  ? "bg-blue-600 text-white shadow-2xs"
                  : "bg-slate-100 text-slate-600 hover:bg-slate-200/80"
              }`}
            >
              {tab.label}
            </button>
          ))}
        </div>

        <button
          type="button"
          disabled={busy}
          onClick={onAddNewWallpaper}
          className="inline-flex items-center gap-1.5 rounded-xl bg-blue-600 px-3.5 py-2 text-xs font-medium text-white shadow-xs transition hover:bg-blue-700 cursor-pointer disabled:opacity-50"
        >
          <FolderPlus className="h-3.5 w-3.5" />
          导入新壁纸并应用
        </button>
      </div>

      {/* Grid */}
      {filtered.length === 0 ? (
        <div className="flex flex-col items-center justify-center rounded-2xl border border-dashed border-slate-300 bg-white/80 py-16 text-center">
          <div className="mb-3 flex h-12 w-12 items-center justify-center rounded-2xl bg-blue-50 text-blue-500">
            <Sparkles className="h-6 w-6" />
          </div>
          <h3 className="text-sm font-semibold text-slate-700">壁纸媒体库暂无内容</h3>
          <p className="mt-1 max-w-sm text-xs text-slate-500">
            当你为任意屏幕设置图片或视频壁纸后，它们会自动保存在这里，方便随时在不同显示器之间快速切换。
          </p>
          <button
            type="button"
            onClick={onAddNewWallpaper}
            className="mt-4 inline-flex items-center gap-1.5 rounded-xl bg-blue-600 px-4 py-2 text-xs font-medium text-white hover:bg-blue-700 cursor-pointer"
          >
            <FolderPlus className="h-3.5 w-3.5" />
            立即选择壁纸文件
          </button>
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-2 lg:grid-cols-3">
          {filtered.map((item) => (
            <div
              key={item.id}
              className="group flex flex-col overflow-hidden rounded-2xl border border-slate-200/90 bg-white shadow-[0_2px_10px_-4px_rgba(15,23,42,0.05)] transition hover:border-blue-300 hover:shadow-md"
            >
              <div className="relative aspect-video w-full overflow-hidden bg-slate-100">
                {item.thumbnailDataUrl ? (
                  <img
                    src={item.thumbnailDataUrl}
                    alt={item.name}
                    className="h-full w-full object-cover transition duration-300 group-hover:scale-105"
                  />
                ) : (
                  <div className="flex h-full w-full items-center justify-center text-slate-300">
                    {item.kind === "video" ? (
                      <Film className="h-8 w-8" />
                    ) : (
                      <ImageIcon className="h-8 w-8" />
                    )}
                  </div>
                )}

                <span
                  className={`absolute top-2 left-2 inline-flex items-center gap-1 rounded-md px-2 py-0.5 text-[10px] font-medium text-white backdrop-blur-xs ${
                    item.kind === "video" ? "bg-blue-600/90" : "bg-slate-800/75"
                  }`}
                >
                  {item.kind === "video" ? (
                    <>
                      <Film className="h-2.5 w-2.5" /> 视频
                    </>
                  ) : item.kind === "gif" ? (
                    "GIF 动图"
                  ) : (
                    <>
                      <ImageIcon className="h-2.5 w-2.5" /> 图片
                    </>
                  )}
                </span>

                <button
                  type="button"
                  onClick={() => onRemoveItem(item.id)}
                  title="从记录中移除"
                  className="absolute top-2 right-2 rounded-lg bg-white/90 p-1.5 text-slate-500 opacity-0 shadow-xs transition group-hover:opacity-100 hover:bg-rose-50 hover:text-rose-600 cursor-pointer"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>

              <div className="flex flex-1 flex-col justify-between p-3">
                <div>
                  <p className="truncate text-xs font-semibold text-slate-800" title={item.name}>
                    {item.name}
                  </p>
                  <p className="mt-0.5 truncate text-[11px] text-slate-400" title={item.path}>
                    {item.exists ? item.path : "源文件已不存在"}
                  </p>
                </div>

                <div className="mt-3 flex items-center gap-1.5">
                  {selectedMonitor && (
                    <button
                      type="button"
                      disabled={!item.exists || busy}
                      onClick={() => onApplyItem(item.path, selectedMonitor.id, false)}
                      className="inline-flex flex-1 items-center justify-center gap-1 rounded-lg bg-blue-50 px-2.5 py-1.5 text-xs font-medium text-blue-700 transition hover:bg-blue-600 hover:text-white cursor-pointer disabled:opacity-40"
                    >
                      <MonitorCheck className="h-3.5 w-3.5" />
                      设为屏幕 #{selectedMonitor.index + 1}
                    </button>
                  )}

                  {monitors.length > 1 && selectedMonitor && (
                    <button
                      type="button"
                      disabled={!item.exists || busy}
                      onClick={() => onApplyItem(item.path, selectedMonitor.id, true)}
                      title="应用到全部屏幕"
                      className="inline-flex items-center justify-center gap-1 rounded-lg border border-slate-200 px-2.5 py-1.5 text-xs font-medium text-slate-600 transition hover:border-blue-300 hover:text-blue-700 cursor-pointer disabled:opacity-40"
                    >
                      <Copy className="h-3 w-3" />
                      全屏
                    </button>
                  )}
                </div>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};
