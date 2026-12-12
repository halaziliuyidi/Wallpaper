<div align="center">

# AuraWall · 纯净多桌面壁纸引擎

[English](./README.md) | **简体中文**

面向 **Windows 10 / 11** 的纯净、轻量、高性能**多显示器独立动态与静态壁纸程序**。配备**现代化浅色设置工作台**，**零外部解码器 DLL 依赖**，支持**每块屏幕独立配置图片/视频、独立开关音乐与实时调节音量、以及被其他程序遮挡时零占用自动暂停**。

![Platform](https://img.shields.io/badge/平台-Windows%2010%20%7C%2011-0078D4?style=flat-square)
![Version](https://img.shields.io/badge/版本-1.0.0-2563EB?style=flat-square)
![Stack](https://img.shields.io/badge/技术栈-Rust%20%2B%20Tauri%202%20%2B%20Direct3D%2011-0F172A?style=flat-square)

</div>

---

## 核心特性

### 1. 多屏幕独立壁纸与可视化拓扑
- **真实物理比例多屏舞台**：进程启动即开启 `Per-Monitor V2` 高分屏 DPI 感知与 EDID 硬件标识识别，按桌面真实排布比例绘制交互式多屏幕画布。
- **每屏独立自由定制**：在同一台电脑的不同显示器上分别设置不同的**视频、GIF 动图或静态图片**壁纸，也支持一键同步应用到所有屏幕。
- **屏幕热插拔与桌面重启自愈**：后台实时监听 `WM_DISPLAYCHANGE` 与 `TaskbarCreated` 系统广播，插拔副屏、修改分辨率或 `explorer.exe` 重启后自动恢复并对齐壁纸层级。

### 2. 纯净原生双渲染管线（零外部 DLL 依赖）
- **GPU 硬件加速视频壁纸 (`MP4 / WebM / MKV / MOV / AVI / WMV`)**：直接基于 Windows 原生 **Media Foundation (`IMFMediaEngine` + `IMFDXGIDeviceManager`)** 与 **Direct3D 11 Flip-Model 交换链 (`DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL`)** 硬解呈现，无需携带上百 MB 的外部 `libmpv.dll`。
- **零运行时开销静态图片 (`PNG / JPG / JPEG / WebP / BMP`)**：按目标显示器的真实物理像素与每屏独立缩放模式（填充 / 适应 / 拉伸 / 居中）1:1 预合成高清图像，通过 Windows 原生 `IDesktopWallpaper` COM 接口点对点应用（运行时 **0% CPU / 0% GPU**）。
- **GIF 动图壁纸 (`GIF`)**：独立帧时序驱动 + Direct3D 11 Flip 交换链流畅渲染。
- **Windows 11 24H2 / 25H2+ 与经典 WorkerW 双桌面架构兼容**：自动识别新版 Win11 Build 26100+/26200+ 的分层桌面（`Progman` 带 `WS_EX_NOREDIRECTIONBITMAP`）与经典 Win10/11 `WorkerW` 模式，将动态壁纸精准嵌入桌面图标层下方，彻底解决新版 Win11 黑屏或遮挡图标问题。

### 3. 每屏幕独立音乐开关与实时音量控制
- **独立背景音乐开关**：每块播放视频壁纸的屏幕都可单独开启或关闭视频原声音乐。
- **0% ~ 100% 实时音量滑块**：拖动音量滑块即可毫秒级平滑调节该屏幕的音频大小；侧边栏与系统托盘菜单同时提供一键全局静音/恢复。

### 4. 智能窗口遮挡检测与省电暂停
- **20×12 网格并集遮挡算法**：按每块显示器的工作区独立计算可见顶层窗口覆盖面积（自动过滤 `DWMWA_CLOAKED` 其他虚拟桌面窗口及后台挂起的 UWP 窗口）。
- **被遮挡时 0% 资源占用**：无论是全屏游戏、浏览器最大化，还是左右分屏并排窗口覆盖屏幕达到阈值（默认 `85%`），该屏幕会自动暂停视频解码与音频（**0% CPU / 0% GPU**），未被遮挡的副屏仍继续正常播放；移开窗口瞬间无缝恢复。
- **锁屏与笔记本电池节能联动**：支持 `Win + L` 系统锁屏自动暂停，以及笔记本切换为电池供电时自动暂停动态壁纸。

### 5. 现代化浅色 UI、首次引导与系统设置模块
- **清爽浅色配置界面**：采用现代化浅色视觉设计，支持将图片或视频文件直接拖入窗口快速设为壁纸，并自动提取视频画面生成高清缩略图预览。
- **首次打开 / 未配置壁纸自动弹窗**：第一次运行软件或当前连接的屏幕尚未配置任何有效壁纸时，自动弹出设置界面引导配置；配置完成后支持静默驻留系统托盘与单实例唤醒。
- **完整的系统设置模块**：
  - **开机自动启动**：直接联动 Windows 当前用户注册表启动项（无需管理员权限，开机静默恢复多屏壁纸）。
  - **启动与关闭窗口行为**：支持配置“已配置壁纸时启动后静默驻留托盘”以及点击关闭按钮时“隐藏到系统托盘（推荐）”或“直接退出程序”。
  - **性能与维护**：支持调节全局遮挡检测总开关、遮挡灵敏度阈值（`75%` / `85%` / `95%`）、视频渲染帧率上限（`30 / 60 / 120 FPS`）、退出时还原原生桌面重绘，以及一键清理图像缓存。

---

## 支持的媒体格式与缩放模式

| 壁纸类型 | 支持扩展名 | 底层渲染引擎 | 音乐与音量调节 | 被遮挡自动暂停 |
| :--- | :--- | :--- | :---: | :---: |
| **视频壁纸** | `.mp4`, `.webm`, `.mkv`, `.mov`, `.avi`, `.m4v`, `.wmv` | `IMFMediaEngine` + `D3D11 Flip SwapChain` | 支持（开关 + `0–100%`） | 支持（暂停时 `0%` 占用） |
| **GIF 动图** | `.gif` | `GifDecoder` + `D3D11 Flip SwapChain` | 无音轨 | 支持（暂停时 `0%` 占用） |
| **静态图片** | `.png`, `.jpg`, `.jpeg`, `.webp`, `.bmp` | `image` 1:1 合成 + `IDesktopWallpaper` COM | 无音轨 | 系统原生静态显示（`0%`） |

**每屏幕独立画面缩放模式**：
- **填充（推荐）**：保持画面比例居中裁切铺满整块屏幕，无拉伸变形。
- **适应**：保持画面比例完整显示在屏幕内，边缘留黑边。
- **拉伸**：拉伸画面以填满屏幕宽高。
- **居中**：保持媒体原始像素尺寸在屏幕中央显示。

---

## 系统要求

- **操作系统**：Windows 10（64 位，1903 及以上）或 Windows 11（含 22H2、23H2、24H2、25H2 Build 26200+）
- **运行环境**：Microsoft Edge WebView2 Runtime（Windows 10/11 系统已内置）
- **显卡要求**：任意支持 DirectX 10 / 11 的核显或独立显卡

---

## 快速开始

### 直接安装 / 使用发行版
1. 从仓库 **Releases (`v1.0.0`)** 下载安装包（`AuraWall_1.0.0_x64-setup.exe` 或 `.msi`）或便携版压缩包。
2. 启动 **AuraWall** —— 首次运行未配置壁纸时会自动弹出浅色设置界面。
3. 在「屏幕与壁纸」页面点击要设置的屏幕，点击 **「选择图片或视频壁纸」**（或直接把本地视频/图片拖进窗口），即可独立设置画面缩放、背景音乐开关、音量大小与遮挡暂停策略。

### 从源码开发与打包

#### 环境准备
- [Rust](https://rustup.rs/)（1.85+ stable，`x86_64-pc-windows-msvc`）
- [Node.js](https://nodejs.org/)（20+）与 `pnpm`

```powershell
# 1. 安装前端依赖
pnpm install

# 2. 启动开发调试模式（前端热重载 + Rust 原生引擎）
pnpm tauri dev

# 3. 运行 Rust 单元测试
cd src-tauri
cargo test
cd ..

# 4. 构建 1.0.0 正式版可执行文件与 Windows 安装包
pnpm tauri build
```

---

## 项目目录结构

```text
Wallpaper/
├── src/                                 # 现代化浅色设置 UI (React 19 + TypeScript + Tailwind CSS 4)
│   ├── App.tsx                          # 主界面布局、文件拖拽绑定、首次配置引导与状态同步
│   ├── api.ts                           # Tauri IPC 命令类型化封装
│   ├── types.ts                         # 前后端共享数据模型定义
│   └── components/
│       ├── MonitorStage.tsx             # 物理比例多屏幕可视化拓扑画布
│       ├── MonitorConfigPanel.tsx       # 单屏幕壁纸源、缩放、音乐/音量与遮挡暂停配置面板
│       ├── LibraryView.tsx              # 本地壁纸历史媒体库（分类筛选与快捷应用）
│       ├── SystemSettingsView.tsx       # 系统设置模块（开机自启、托盘、节能阈值、帧率与缓存）
│       └── Switch.tsx                   # 浅色主题圆角开关组件
└── src-tauri/                           # Rust 高性能原生后端引擎
    └── src/
        ├── main.rs                      # Per-Monitor V2 DPI 感知入口
        ├── lib.rs                       # 单实例唤醒、首次/未配置自动弹窗逻辑与系统托盘菜单
        ├── config.rs                    # JSON 配置持久化与媒体库管理
        ├── autostart.rs                 # Windows 注册表开机自启动管理
        ├── commands.rs                  # 异步非阻塞 Tauri 命令集
        └── engine/
            ├── mod.rs                   # 多显示器会话总控与 350ms 后台巡检守护线程
            ├── monitors.rs              # Win32 物理显示器与 EDID PnP 稳定枚举
            ├── desktop_layer.rs         # Win11 24H2/25H2 分层桌面与经典 WorkerW 双兼容挂载器
            ├── image_wallpaper.rs       # 1:1 图像缩放合成、视频首帧缩略图提取与 IDesktopWallpaper
            ├── video_player.rs          # D3D11 Flip 交换链 + IMFMediaEngine 硬解音视频与 GIF 渲染线程
            └── occlusion.rs             # 20x12 网格并集窗口遮挡检测及锁屏/电池状态探测
```

### 本地配置与缓存路径
- **配置文件**：`%APPDATA%\AuraWall\config.json`
- **图像与缩略图缓存**：`%LOCALAPPDATA%\AuraWall\`（可随时在「系统设置」中一键打开或清理）
