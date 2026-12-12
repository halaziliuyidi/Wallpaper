import React, { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import {
  Grid,
  Layers,
  Monitor,
  Pause,
  Play,
  Settings,
  Sparkles,
  Volume2,
  VolumeX,
} from "lucide-react";
import {
  clearCache,
  clearMonitorWallpaper,
  getAppState,
  openFolderInExplorer,
  pickWallpaperFile,
  refreshMonitors,
  removeLibraryItem,
  setGlobalMuted,
  setManualPaused,
  setMonitorWallpaper,
  SUPPORTED_EXTENSIONS,
  updateMonitorOptions,
  updateSystemSettings,
} from "./api";
import type { AppStateSnapshot, FitMode, SystemSettings } from "./types";
import { MonitorStage } from "./components/MonitorStage";
import { MonitorConfigPanel } from "./components/MonitorConfigPanel";
import { LibraryView } from "./components/LibraryView";
import { SystemSettingsView } from "./components/SystemSettingsView";

type NavTab = "monitors" | "library" | "system";

export const App: React.FC = () => {
  const [state, setState] = useState<AppStateSnapshot | null>(null);
  const [activeTab, setActiveTab] = useState<NavTab>("monitors");
  const [selectedMonitorId, setSelectedMonitorId] = useState<string>("");
  const [busy, setBusy] = useState<boolean>(false);
  const [refreshingMonitors, setRefreshingMonitors] = useState<boolean>(false);
  const [isDraggingFile, setIsDraggingFile] = useState<boolean>(false);
  const [toast, setToast] = useState<{ text: string; kind: "ok" | "err" } | null>(null);

  const showToast = useCallback((text: string, kind: "ok" | "err" = "ok") => {
    setToast({ text, kind });
  }, []);

  useEffect(() => {
    if (!toast) return;
    const t = window.setTimeout(() => setToast(null), 3000);
    return () => window.clearTimeout(t);
  }, [toast]);

  const applySnapshot = useCallback((snap: AppStateSnapshot) => {
    setState(snap);
    setSelectedMonitorId((prev) => {
      if (prev && snap.monitors.some((m) => m.monitor.id === prev)) {
        return prev;
      }
      const primary = snap.monitors.find((m) => m.monitor.isPrimary);
      return primary?.monitor.id ?? snap.monitors[0]?.monitor.id ?? "";
    });
  }, []);

  // Initial state load & backend event subscription
  useEffect(() => {
    getAppState()
      .then(applySnapshot)
      .catch((err) => showToast(String(err), "err"));

    const unlistenPromise = listen<AppStateSnapshot>("aurawall://state-changed", (event) => {
      applySnapshot(event.payload);
    });

    return () => {
      unlistenPromise.then((fn) => fn());
    };
  }, [applySnapshot, showToast]);

  // Native file drag-and-drop onto window to assign wallpaper to selected monitor
  useEffect(() => {
    const unlistenDrop = getCurrentWebview().onDragDropEvent(async (event) => {
      if (event.payload.type === "enter" || event.payload.type === "over") {
        setIsDraggingFile(true);
      } else if (event.payload.type === "leave") {
        setIsDraggingFile(false);
      } else if (event.payload.type === "drop") {
        setIsDraggingFile(false);
        const filePath = event.payload.paths[0];
        if (!filePath || !selectedMonitorId) return;
        const ext = filePath.split(".").pop()?.toLowerCase() ?? "";
        if (!SUPPORTED_EXTENSIONS.includes(ext)) {
          showToast("不支持该文件格式，请拖入常见图片或视频文件", "err");
          return;
        }
        try {
          setBusy(true);
          const snap = await setMonitorWallpaper(selectedMonitorId, filePath, false);
          applySnapshot(snap);
          showToast("已成功应用拖入的壁纸");
        } catch (err) {
          showToast(String(err), "err");
        } finally {
          setBusy(false);
        }
      }
    });

    return () => {
      unlistenDrop.then((fn) => fn());
    };
  }, [selectedMonitorId, applySnapshot, showToast]);

  const handleChooseFile = async (applyToAll = false) => {
    const targetId = selectedMonitorId || state?.monitors[0]?.monitor.id;
    if (!targetId) return;
    try {
      const picked = await pickWallpaperFile();
      if (!picked) return;
      setBusy(true);
      const snap = await setMonitorWallpaper(targetId, picked, applyToAll);
      applySnapshot(snap);
      showToast(applyToAll ? "已同步应用壁纸到全部屏幕" : "壁纸设置已生效");
    } catch (err) {
      showToast(String(err), "err");
    } finally {
      setBusy(false);
    }
  };

  const handleApplySpecificFile = async (
    filePath: string,
    monitorId: string,
    applyToAll: boolean
  ) => {
    try {
      setBusy(true);
      const snap = await setMonitorWallpaper(monitorId, filePath, applyToAll);
      applySnapshot(snap);
      showToast(applyToAll ? "已应用到全部屏幕" : "壁纸已切换");
    } catch (err) {
      showToast(String(err), "err");
    } finally {
      setBusy(false);
    }
  };

  const handleUpdateMonitorOpts = async (opts: {
    fitMode?: FitMode;
    audioEnabled?: boolean;
    volume?: number;
    pauseOnOcclusion?: boolean;
  }) => {
    if (!selectedMonitorId) return;
    try {
      const snap = await updateMonitorOptions({
        monitorId: selectedMonitorId,
        ...opts,
      });
      applySnapshot(snap);
    } catch (err) {
      showToast(String(err), "err");
    }
  };

  const handleClearMonitor = async () => {
    if (!selectedMonitorId) return;
    try {
      setBusy(true);
      const snap = await clearMonitorWallpaper(selectedMonitorId);
      applySnapshot(snap);
      showToast("已移除该屏幕的动态壁纸配置");
    } catch (err) {
      showToast(String(err), "err");
    } finally {
      setBusy(false);
    }
  };

  const handleRefreshMonitors = async () => {
    try {
      setRefreshingMonitors(true);
      const snap = await refreshMonitors();
      applySnapshot(snap);
      showToast(`已刷新屏幕状态（共 ${snap.monitors.length} 块显示器）`);
    } catch (err) {
      showToast(String(err), "err");
    } finally {
      setRefreshingMonitors(false);
    }
  };

  const handleUpdateSystem = async (next: SystemSettings) => {
    try {
      setBusy(true);
      const snap = await updateSystemSettings(next);
      applySnapshot(snap);
      showToast("系统设置已保存");
    } catch (err) {
      showToast(String(err), "err");
    } finally {
      setBusy(false);
    }
  };

  const handleClearCache = async () => {
    try {
      setBusy(true);
      const snap = await clearCache();
      applySnapshot(snap);
      showToast("已清理图像与缩略图缓存");
    } catch (err) {
      showToast(String(err), "err");
    } finally {
      setBusy(false);
    }
  };

  if (!state) {
    return (
      <div className="flex h-screen w-screen items-center justify-center bg-[#F4F6FA]">
        <div className="flex items-center gap-2.5 rounded-2xl bg-white px-5 py-3.5 text-sm font-medium text-slate-600 shadow-sm border border-slate-200/80">
          <div className="h-4 w-4 animate-spin rounded-full border-2 border-blue-600 border-t-transparent" />
          正在加载多屏桌面环境...
        </div>
      </div>
    );
  }

  const currentMonitorStatus = state.monitors.find(
    (m) => m.monitor.id === selectedMonitorId
  ) ?? state.monitors[0];

  return (
    <div className="relative flex h-screen w-screen overflow-hidden bg-[#F4F6FA] text-slate-800">
      {/* Drag-and-drop light overlay */}
      {isDraggingFile && (
        <div className="pointer-events-none absolute inset-3 z-50 flex flex-col items-center justify-center rounded-2xl border-2 border-dashed border-blue-500 bg-blue-50/90 backdrop-blur-xs">
          <Sparkles className="mb-2 h-8 w-8 text-blue-600" />
          <p className="text-base font-semibold text-blue-800">
            松开鼠标即可设为「{currentMonitorStatus?.monitor.name ?? "当前屏幕"}」的壁纸
          </p>
          <p className="mt-1 text-xs text-blue-600">支持本地高清视频、GIF 动图与静态图片</p>
        </div>
      )}

      {/* Toast Notification */}
      {toast && (
        <div
          className={`fixed top-4 right-5 z-50 flex items-center gap-2 rounded-xl border px-4 py-2.5 text-xs font-medium shadow-lg transition-all ${
            toast.kind === "err"
              ? "border-rose-200 bg-rose-50 text-rose-700"
              : "border-slate-200 bg-white text-slate-800"
          }`}
        >
          <span
            className={`h-2 w-2 rounded-full ${
              toast.kind === "err" ? "bg-rose-500" : "bg-emerald-500"
            }`}
          />
          {toast.text}
        </div>
      )}

      {/* Left Navigation Sidebar */}
      <aside className="flex w-[224px] shrink-0 flex-col justify-between border-r border-slate-200/90 bg-white/90 p-4 backdrop-blur-md">
        <div>
          {/* Brand Header */}
          <div className="mb-6 flex items-center gap-2.5 px-1.5 pt-1">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-gradient-to-br from-blue-600 to-indigo-600 text-white shadow-sm">
              <Layers className="h-5 w-5" />
            </div>
            <div>
              <h1 className="text-base font-bold tracking-tight text-slate-900">
                AuraWall
              </h1>
              <p className="text-[11px] text-slate-400">纯净多桌面壁纸引擎</p>
            </div>
          </div>

          {/* Nav Links */}
          <nav className="space-y-1">
            {(
              [
                {
                  id: "monitors",
                  label: "屏幕与壁纸",
                  icon: Monitor,
                  badge: `${state.monitors.length}`,
                },
                {
                  id: "library",
                  label: "壁纸媒体库",
                  icon: Grid,
                  badge: state.library.length > 0 ? `${state.library.length}` : undefined,
                },
                {
                  id: "system",
                  label: "系统设置",
                  icon: Settings,
                },
              ] as const
            ).map((item) => {
              const Icon = item.icon;
              const active = activeTab === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setActiveTab(item.id)}
                  className={`flex w-full items-center justify-between rounded-xl px-3 py-2.5 text-sm font-medium transition cursor-pointer ${
                    active
                      ? "bg-blue-50 text-blue-700"
                      : "text-slate-600 hover:bg-slate-100/80 hover:text-slate-900"
                  }`}
                >
                  <span className="flex items-center gap-2.5">
                    <Icon
                      className={`h-4 w-4 ${active ? "text-blue-600" : "text-slate-400"}`}
                    />
                    {item.label}
                  </span>
                  {"badge" in item && item.badge && (
                    <span
                      className={`rounded-full px-2 py-0.5 text-[11px] font-semibold ${
                        active
                          ? "bg-blue-100 text-blue-700"
                          : "bg-slate-100 text-slate-500"
                      }`}
                    >
                      {item.badge}
                    </span>
                  )}
                </button>
              );
            })}
          </nav>
        </div>

        {/* Quick Global Controls Card */}
        <div className="rounded-2xl border border-slate-200/80 bg-slate-50/90 p-3">
          <div className="mb-2 flex items-center justify-between text-[11px] text-slate-500">
            <span>全局快捷控制</span>
            <span className="font-medium text-slate-700">
              {state.activeDynamicCount} 动态层
            </span>
          </div>
          <div className="grid grid-cols-2 gap-1.5">
            <button
              type="button"
              onClick={async () => {
                const snap = await setManualPaused(!state.manualPaused);
                applySnapshot(snap);
              }}
              className={`inline-flex items-center justify-center gap-1 rounded-xl border px-2.5 py-2 text-xs font-medium transition cursor-pointer ${
                state.manualPaused
                  ? "border-amber-300 bg-amber-50 text-amber-700"
                  : "border-slate-200 bg-white text-slate-700 hover:bg-slate-100"
              }`}
            >
              {state.manualPaused ? (
                <>
                  <Play className="h-3.5 w-3.5 fill-current" /> 恢复
                </>
              ) : (
                <>
                  <Pause className="h-3.5 w-3.5" /> 暂停
                </>
              )}
            </button>

            <button
              type="button"
              onClick={async () => {
                const snap = await setGlobalMuted(!state.globalMuted);
                applySnapshot(snap);
              }}
              className={`inline-flex items-center justify-center gap-1 rounded-xl border px-2.5 py-2 text-xs font-medium transition cursor-pointer ${
                state.globalMuted
                  ? "border-rose-200 bg-rose-50 text-rose-600"
                  : "border-slate-200 bg-white text-slate-700 hover:bg-slate-100"
              }`}
            >
              {state.globalMuted ? (
                <>
                  <VolumeX className="h-3.5 w-3.5" /> 已静音
                </>
              ) : (
                <>
                  <Volume2 className="h-3.5 w-3.5" /> 声音
                </>
              )}
            </button>
          </div>
        </div>
      </aside>

      {/* Main Content Area */}
      <main className="flex-1 overflow-y-auto p-6">
        <div className="mx-auto max-w-5xl space-y-4">
          {/* First-time / Unconfigured Setup Onboarding Banner */}
          {state.needsSetup && (
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-blue-200/90 bg-gradient-to-r from-blue-50 via-indigo-50/70 to-sky-50 px-5 py-4 shadow-2xs">
              <div className="flex items-center gap-3">
                <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-blue-600 text-white shadow-xs">
                  <Sparkles className="h-5 w-5" />
                </div>
                <div>
                  <h2 className="text-sm font-semibold text-slate-900">
                    欢迎使用 AuraWall · 请设置你的第一张桌面壁纸
                  </h2>
                  <p className="mt-0.5 text-xs text-slate-600">
                    检测到当前尚未配置壁纸。点击屏幕并选择本地高清视频或图片，每块屏幕都可独立设定画面、背景音乐与遮挡暂停规则。
                  </p>
                </div>
              </div>

              <button
                type="button"
                onClick={() => {
                  setActiveTab("monitors");
                  handleChooseFile(false);
                }}
                className="rounded-xl bg-blue-600 px-4 py-2 text-xs font-semibold text-white shadow-xs transition hover:bg-blue-700 cursor-pointer"
              >
                立即选择壁纸
              </button>
            </div>
          )}

          {activeTab === "monitors" && (
            <>
              <MonitorStage
                monitors={state.monitors}
                selectedMonitorId={selectedMonitorId}
                globalMuted={state.globalMuted}
                refreshing={refreshingMonitors}
                onSelectMonitor={setSelectedMonitorId}
                onRefreshMonitors={handleRefreshMonitors}
              />

              <MonitorConfigPanel
                status={currentMonitorStatus}
                monitorCount={state.monitors.length}
                system={state.system}
                globalMuted={state.globalMuted}
                busy={busy}
                onChooseFile={handleChooseFile}
                onApplyCurrentToAll={() => {
                  if (currentMonitorStatus?.wallpaper) {
                    handleApplySpecificFile(
                      currentMonitorStatus.wallpaper.path,
                      currentMonitorStatus.monitor.id,
                      true
                    );
                  }
                }}
                onClearWallpaper={handleClearMonitor}
                onUpdateOptions={handleUpdateMonitorOpts}
              />
            </>
          )}

          {activeTab === "library" && (
            <LibraryView
              library={state.library}
              monitors={state.monitors}
              selectedMonitorId={selectedMonitorId}
              busy={busy}
              onAddNewWallpaper={() => handleChooseFile(false)}
              onApplyItem={handleApplySpecificFile}
              onRemoveItem={async (id) => {
                try {
                  const snap = await removeLibraryItem(id);
                  applySnapshot(snap);
                } catch (err) {
                  showToast(String(err), "err");
                }
              }}
            />
          )}

          {activeTab === "system" && (
            <SystemSettingsView
              state={state}
              busy={busy}
              onUpdateSystem={handleUpdateSystem}
              onClearCache={handleClearCache}
              onOpenFolder={(p) =>
                openFolderInExplorer(p).catch((err) => showToast(String(err), "err"))
              }
            />
          )}
        </div>
      </main>
    </div>
  );
};

export default App;
