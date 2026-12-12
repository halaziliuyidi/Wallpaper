import React from "react";
import {
  BatteryCharging,
  Cpu,
  FolderOpen,
  Gauge,
  Power,
  ShieldCheck,
  Sparkles,
  Trash2,
} from "lucide-react";
import type { AppStateSnapshot, CloseAction, SystemSettings } from "../types";
import { Switch } from "./Switch";

interface SystemSettingsViewProps {
  state: AppStateSnapshot;
  busy: boolean;
  onUpdateSystem: (next: SystemSettings) => void;
  onClearCache: () => void;
  onOpenFolder: (path: string) => void;
}

export const SystemSettingsView: React.FC<SystemSettingsViewProps> = ({
  state,
  busy,
  onUpdateSystem,
  onClearCache,
  onOpenFolder,
}) => {
  const { system } = state;

  const patch = (partial: Partial<SystemSettings>) => {
    onUpdateSystem({
      ...system,
      ...partial,
    });
  };

  return (
    <div className="space-y-4 pb-4">
      {/* Group 1: Startup & Window Behavior */}
      <section className="rounded-2xl border border-slate-200/90 bg-white p-5 shadow-[0_2px_12px_-4px_rgba(15,23,42,0.05)]">
        <div className="mb-4 flex items-center gap-2.5">
          <div className="flex h-8 w-8 items-center justify-center rounded-xl bg-blue-50 text-blue-600">
            <Power className="h-4 w-4" />
          </div>
          <div>
            <h3 className="text-sm font-semibold text-slate-800">启动与系统托盘</h3>
            <p className="text-xs text-slate-500">管理开机自动启动、默认窗口弹出与后台常驻行为</p>
          </div>
        </div>

        <div className="divide-y divide-slate-100">
          <div className="flex items-center justify-between py-3.5 first:pt-0">
            <div>
              <div className="text-sm font-medium text-slate-800">开机自动启动</div>
              <div className="text-xs text-slate-500">
                登录 Windows 时自动在后台静默恢复所有显示器的壁纸配置
              </div>
            </div>
            <Switch
              checked={system.autostart}
              disabled={busy}
              ariaLabel="开机自动启动"
              onChange={(checked) => patch({ autostart: checked })}
            />
          </div>

          <div className="flex items-center justify-between py-3.5">
            <div>
              <div className="text-sm font-medium text-slate-800">
                已配置壁纸时启动后静默驻留托盘
              </div>
              <div className="text-xs text-slate-500">
                开启后启动不主动弹窗；若首次打开或尚未配置壁纸，仍会自动弹出设置界面
              </div>
            </div>
            <Switch
              checked={system.startMinimized}
              disabled={busy}
              ariaLabel="启动后静默驻留托盘"
              onChange={(checked) => patch({ startMinimized: checked })}
            />
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 py-3.5 last:pb-0">
            <div>
              <div className="text-sm font-medium text-slate-800">关闭设置窗口时</div>
              <div className="text-xs text-slate-500">
                动态壁纸需要后台轻量引擎维持播放，推荐最小化至系统托盘
              </div>
            </div>
            <div className="inline-flex rounded-xl border border-slate-200 bg-slate-50 p-1">
              {(
                [
                  { value: "minimize_to_tray", label: "隐藏到系统托盘 (推荐)" },
                  { value: "exit_app", label: "直接退出程序" },
                ] as { value: CloseAction; label: string }[]
              ).map((opt) => (
                <button
                  key={opt.value}
                  type="button"
                  onClick={() => patch({ closeAction: opt.value })}
                  className={`rounded-lg px-3 py-1.5 text-xs font-medium transition cursor-pointer ${
                    system.closeAction === opt.value
                      ? "bg-white text-blue-700 shadow-xs"
                      : "text-slate-600 hover:text-slate-800"
                  }`}
                >
                  {opt.label}
                </button>
              ))}
            </div>
          </div>
        </div>
      </section>

      {/* Group 2: Smart Occlusion & Power Saving */}
      <section className="rounded-2xl border border-slate-200/90 bg-white p-5 shadow-[0_2px_12px_-4px_rgba(15,23,42,0.05)]">
        <div className="mb-4 flex items-center gap-2.5">
          <div className="flex h-8 w-8 items-center justify-center rounded-xl bg-emerald-50 text-emerald-600">
            <BatteryCharging className="h-4 w-4" />
          </div>
          <div>
            <h3 className="text-sm font-semibold text-slate-800">智能遮挡与节能策略</h3>
            <p className="text-xs text-slate-500">
              按每个屏幕独立监测窗口遮挡，自动暂停被盖住的视频解码与音频输出
            </p>
          </div>
        </div>

        <div className="divide-y divide-slate-100">
          <div className="flex items-center justify-between py-3.5 first:pt-0">
            <div>
              <div className="text-sm font-medium text-slate-800">启用智能窗口遮挡检测</div>
              <div className="text-xs text-slate-500">
                总开关：开启后各屏幕可根据自身设置，在被其他程序遮挡时零占用自动暂停
              </div>
            </div>
            <Switch
              checked={system.globalOcclusionEnabled}
              disabled={busy}
              ariaLabel="启用智能窗口遮挡检测"
              onChange={(checked) => patch({ globalOcclusionEnabled: checked })}
            />
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 py-3.5">
            <div>
              <div className="text-sm font-medium text-slate-800">
                遮挡暂停面积阈值（当前：{system.occlusionThresholdPercent}%）
              </div>
              <div className="text-xs text-slate-500">
                当单个最大化窗口或多个并排窗口覆盖某屏幕工作区达到此比例时判定为遮挡
              </div>
            </div>
            <div className="inline-flex rounded-xl border border-slate-200 bg-slate-50 p-1">
              {[
                { val: 75, label: "75% 灵敏" },
                { val: 85, label: "85% 均衡" },
                { val: 95, label: "95% 仅最大化/全屏" },
              ].map((preset) => (
                <button
                  key={preset.val}
                  type="button"
                  disabled={!system.globalOcclusionEnabled}
                  onClick={() => patch({ occlusionThresholdPercent: preset.val })}
                  className={`rounded-lg px-3 py-1.5 text-xs font-medium transition cursor-pointer disabled:opacity-45 ${
                    system.occlusionThresholdPercent === preset.val
                      ? "bg-white text-blue-700 shadow-xs"
                      : "text-slate-600 hover:text-slate-800"
                  }`}
                >
                  {preset.label}
                </button>
              ))}
            </div>
          </div>

          <div className="flex items-center justify-between py-3.5">
            <div>
              <div className="text-sm font-medium text-slate-800">系统锁屏时自动暂停</div>
              <div className="text-xs text-slate-500">
                Win + L 锁屏或进入安全桌面时立即暂停所有动态壁纸与声音
              </div>
            </div>
            <Switch
              checked={system.pauseOnLock}
              disabled={busy}
              ariaLabel="系统锁屏时自动暂停"
              onChange={(checked) => patch({ pauseOnLock: checked })}
            />
          </div>

          <div className="flex items-center justify-between py-3.5 last:pb-0">
            <div>
              <div className="flex items-center gap-2 text-sm font-medium text-slate-800">
                使用电池供电时自动暂停
                <span className="rounded bg-slate-100 px-1.5 py-0.5 text-[10px] font-normal text-slate-500">
                  当前：{state.onBattery ? "电池供电" : "交流电源"}
                </span>
              </div>
              <div className="text-xs text-slate-500">
                适合笔记本电脑在不插电外出时显著延长续航时间
              </div>
            </div>
            <Switch
              checked={system.pauseOnBattery}
              disabled={busy}
              ariaLabel="使用电池供电时自动暂停"
              onChange={(checked) => patch({ pauseOnBattery: checked })}
            />
          </div>
        </div>
      </section>

      {/* Group 3: Performance & Diagnostics */}
      <section className="rounded-2xl border border-slate-200/90 bg-white p-5 shadow-[0_2px_12px_-4px_rgba(15,23,42,0.05)]">
        <div className="mb-4 flex items-center gap-2.5">
          <div className="flex h-8 w-8 items-center justify-center rounded-xl bg-indigo-50 text-indigo-600">
            <Gauge className="h-4 w-4" />
          </div>
          <div>
            <h3 className="text-sm font-semibold text-slate-800">渲染性能与数据维护</h3>
            <p className="text-xs text-slate-500">原生 Direct3D 11 + Media Foundation 硬件加速管线设置</p>
          </div>
        </div>

        <div className="divide-y divide-slate-100">
          <div className="flex flex-wrap items-center justify-between gap-3 py-3.5 first:pt-0">
            <div>
              <div className="text-sm font-medium text-slate-800">视频渲染帧率上限</div>
              <div className="text-xs text-slate-500">
                30 FPS 更省显卡功耗，60 FPS 兼顾极致流畅度与低占用
              </div>
            </div>
            <div className="inline-flex rounded-xl border border-slate-200 bg-slate-50 p-1">
              {[
                { fps: 30, label: "30 FPS 省电" },
                { fps: 60, label: "60 FPS 标准" },
                { fps: 120, label: "120 FPS 高刷" },
              ].map((item) => (
                <button
                  key={item.fps}
                  type="button"
                  onClick={() => patch({ targetFps: item.fps })}
                  className={`rounded-lg px-3 py-1.5 text-xs font-medium transition cursor-pointer ${
                    system.targetFps === item.fps
                      ? "bg-white text-blue-700 shadow-xs"
                      : "text-slate-600 hover:text-slate-800"
                  }`}
                >
                  {item.label}
                </button>
              ))}
            </div>
          </div>

          <div className="flex items-center justify-between py-3.5">
            <div>
              <div className="text-sm font-medium text-slate-800">
                退出程序时自动刷新恢复原生桌面
              </div>
              <div className="text-xs text-slate-500">
                完全退出 AuraWall 时卸载动态渲染窗口并保持底层壁纸干净显示
              </div>
            </div>
            <Switch
              checked={system.restoreWallpaperOnExit}
              disabled={busy}
              ariaLabel="退出程序时自动刷新恢复原生桌面"
              onChange={(checked) => patch({ restoreWallpaperOnExit: checked })}
            />
          </div>

          <div className="pt-3.5">
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200/80 bg-slate-50/70 p-3.5">
              <div className="space-y-1 text-xs">
                <div className="flex items-center gap-1.5 font-medium text-slate-700">
                  <Cpu className="h-3.5 w-3.5 text-blue-600" />
                  桌面合成架构：{state.desktopModeLabel}
                </div>
                <div className="flex items-center gap-1.5 text-slate-500">
                  <ShieldCheck className="h-3.5 w-3.5 text-emerald-600" />
                  活跃动态播放器：{state.activeDynamicCount} 个 · 零外部解码器依赖
                </div>
              </div>

              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => onOpenFolder(state.configDir)}
                  className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 transition hover:border-slate-300 hover:bg-slate-50 cursor-pointer"
                >
                  <FolderOpen className="h-3.5 w-3.5" />
                  配置目录
                </button>
                <button
                  type="button"
                  disabled={busy}
                  onClick={onClearCache}
                  className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 transition hover:border-rose-200 hover:bg-rose-50 hover:text-rose-600 cursor-pointer disabled:opacity-50"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  清理图像缓存
                </button>
              </div>
            </div>
          </div>
        </div>
      </section>

      <div className="flex items-center justify-center gap-1.5 pt-1 text-[11px] text-slate-400">
        <Sparkles className="h-3 w-3" />
        AuraWall v1.0.0 · Rust + Tauri 2 + Direct3D 11 原生多桌面壁纸引擎
      </div>
    </div>
  );
};
