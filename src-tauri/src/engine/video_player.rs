use crate::config::{FitMode, WallpaperKind};
use crate::engine::desktop_layer::{
    attach_window_to_desktop, create_wallpaper_host_window, pump_thread_messages,
    refresh_desktop_surface, update_attached_window_bounds, DesktopMountMode,
};
use image::codecs::gif::GifDecoder;
use image::AnimationDecoder;
use parking_lot::Mutex;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::core::{BSTR, Interface};
use windows::Win32::Foundation::{HMODULE, HWND, RECT};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_10_0, D3D_FEATURE_LEVEL_10_1,
    D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread,
    ID3D11RenderTargetView, ID3D11Texture2D, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIAdapter, IDXGIDevice, IDXGIFactory2, IDXGISwapChain1, DXGI_PRESENT,
    DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG,
    DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Media::MediaFoundation::{
    CLSID_MFMediaEngineClassFactory, IMFAttributes, IMFDXGIDeviceManager, IMFMediaEngine,
    IMFMediaEngineClassFactory, IMFMediaEngineNotify, IMFMediaEngineNotify_Impl, MFARGB,
    MFCreateAttributes, MFCreateDXGIDeviceManager, MFShutdown, MFStartup, MFVideoNormalizedRect,
    MF_MEDIA_ENGINE_CALLBACK, MF_MEDIA_ENGINE_DXGI_MANAGER, MF_MEDIA_ENGINE_EVENT_CANPLAY,
    MF_MEDIA_ENGINE_EVENT_ENDED, MF_MEDIA_ENGINE_EVENT_ERROR, MF_MEDIA_ENGINE_EVENT_LOADEDDATA,
    MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, MF_VERSION,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::UI::WindowsAndMessaging::DestroyWindow;
use windows_core::implement;

fn fit_to_u8(fit: FitMode) -> u8 {
    match fit {
        FitMode::Fill => 0,
        FitMode::Fit => 1,
        FitMode::Stretch => 2,
        FitMode::Center => 3,
    }
}

fn u8_to_fit(v: u8) -> FitMode {
    match v {
        1 => FitMode::Fit,
        2 => FitMode::Stretch,
        3 => FitMode::Center,
        _ => FitMode::Fill,
    }
}

pub struct SharedPlayerState {
    pub stop: AtomicBool,
    pub remount_requested: AtomicBool,
    pub effective_paused: AtomicBool,
    pub audio_enabled: AtomicBool,
    pub volume: AtomicU8,
    pub fit_mode: AtomicU8,
    pub target_fps: AtomicU32,
    pub bounds: Mutex<(i32, i32, i32, i32)>,
    pub bounds_dirty: AtomicBool,
    pub force_redraw: AtomicBool,
    pub mount_mode: Mutex<DesktopMountMode>,
    pub last_error: Mutex<Option<String>>,
}

pub struct DynamicWallpaperSession {
    pub path: String,
    pub kind: WallpaperKind,
    state: Arc<SharedPlayerState>,
    worker: Option<JoinHandle<()>>,
}

impl DynamicWallpaperSession {
    pub fn spawn(
        path: String,
        kind: WallpaperKind,
        monitor_rect: (i32, i32, i32, i32),
        fit_mode: FitMode,
        audio_enabled: bool,
        volume: u8,
        target_fps: u32,
        initially_paused: bool,
    ) -> Result<Self, String> {
        let state = Arc::new(SharedPlayerState {
            stop: AtomicBool::new(false),
            remount_requested: AtomicBool::new(false),
            effective_paused: AtomicBool::new(initially_paused),
            audio_enabled: AtomicBool::new(audio_enabled),
            volume: AtomicU8::new(volume.min(100)),
            fit_mode: AtomicU8::new(fit_to_u8(fit_mode)),
            target_fps: AtomicU32::new(target_fps.clamp(15, 120)),
            bounds: Mutex::new(monitor_rect),
            bounds_dirty: AtomicBool::new(false),
            force_redraw: AtomicBool::new(true),
            mount_mode: Mutex::new(DesktopMountMode::RaisedLayeredProgman),
            last_error: Mutex::new(None),
        });

        let thread_state = state.clone();
        let media_path = path.clone();

        let worker = std::thread::Builder::new()
            .name("aurawall-player".into())
            .spawn(move || {
                run_player_thread(media_path, kind, thread_state);
            })
            .map_err(|e| format!("启动动态壁纸渲染线程失败: {e}"))?;

        Ok(Self {
            path,
            kind,
            state,
            worker: Some(worker),
        })
    }

    pub fn set_audio(&self, enabled: bool, volume: u8) {
        self.state.audio_enabled.store(enabled, Ordering::Release);
        self.state.volume.store(volume.min(100), Ordering::Release);
    }

    pub fn set_fit_mode(&self, fit_mode: FitMode) {
        self.state
            .fit_mode
            .store(fit_to_u8(fit_mode), Ordering::Release);
        self.state.force_redraw.store(true, Ordering::Release);
    }

    pub fn set_target_fps(&self, fps: u32) {
        self.state
            .target_fps
            .store(fps.clamp(15, 120), Ordering::Release);
    }

    pub fn set_paused(&self, paused: bool) {
        let prev = self.state.effective_paused.swap(paused, Ordering::AcqRel);
        if prev && !paused {
            self.state.force_redraw.store(true, Ordering::Release);
        }
    }

    pub fn is_paused(&self) -> bool {
        self.state.effective_paused.load(Ordering::Acquire)
    }

    pub fn update_bounds(&self, rect: (i32, i32, i32, i32)) {
        let mut guard = self.state.bounds.lock();
        if *guard != rect {
            *guard = rect;
            self.state.bounds_dirty.store(true, Ordering::Release);
            self.state.force_redraw.store(true, Ordering::Release);
        }
    }

    pub fn request_remount(&self) {
        self.state.remount_requested.store(true, Ordering::Release);
        self.state.force_redraw.store(true, Ordering::Release);
    }

    pub fn mount_mode(&self) -> DesktopMountMode {
        *self.state.mount_mode.lock()
    }

    pub fn last_error(&self) -> Option<String> {
        self.state.last_error.lock().clone()
    }

    pub fn stop_and_join(&mut self) {
        self.state.stop.store(true, Ordering::Release);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for DynamicWallpaperSession {
    fn drop(&mut self) {
        self.stop_and_join();
    }
}

#[implement(IMFMediaEngineNotify)]
struct MediaEngineCallback {
    ready: Arc<AtomicBool>,
    ended: Arc<AtomicBool>,
    errored: Arc<AtomicBool>,
}

impl IMFMediaEngineNotify_Impl for MediaEngineCallback_Impl {
    fn EventNotify(&self, event: u32, _param1: usize, _param2: u32) -> windows::core::Result<()> {
        if event == MF_MEDIA_ENGINE_EVENT_CANPLAY.0 as u32
            || event == MF_MEDIA_ENGINE_EVENT_LOADEDDATA.0 as u32
        {
            self.ready.store(true, Ordering::Release);
        } else if event == MF_MEDIA_ENGINE_EVENT_ENDED.0 as u32 {
            self.ended.store(true, Ordering::Release);
        } else if event == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 {
            self.errored.store(true, Ordering::Release);
        }
        Ok(())
    }
}

struct D3dSwapSurface {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    swapchain: IDXGISwapChain1,
    width: u32,
    height: u32,
}

impl D3dSwapSurface {
    unsafe fn create(hwnd: HWND, width: u32, height: u32) -> Result<Self, String> {
        let feature_levels = [
            D3D_FEATURE_LEVEL_11_1,
            D3D_FEATURE_LEVEL_11_0,
            D3D_FEATURE_LEVEL_10_1,
            D3D_FEATURE_LEVEL_10_0,
        ];

        let mut device: Option<ID3D11Device> = None;
        let mut context: Option<ID3D11DeviceContext> = None;

        // Try hardware video acceleration flag first, fallback to standard BGRA D3D11 device
        let res = D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
            Some(&feature_levels),
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        );

        if res.is_err() {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .map_err(|e| format!("创建 D3D11 设备失败: {e}"))?;
        }

        let device = device.ok_or("D3D11Device 为空")?;
        let context = context.ok_or("D3D11DeviceContext 为空")?;

        if let Ok(mt) = device.cast::<ID3D11Multithread>() {
            let _ = mt.SetMultithreadProtected(true);
        }

        let dxgi_device: IDXGIDevice = device
            .cast()
            .map_err(|e| format!("获取 IDXGIDevice 失败: {e}"))?;
        let adapter: IDXGIAdapter = dxgi_device
            .GetAdapter()
            .map_err(|e| format!("获取 IDXGIAdapter 失败: {e}"))?;
        let factory: IDXGIFactory2 = adapter
            .GetParent()
            .map_err(|e| format!("获取 IDXGIFactory2 失败: {e}"))?;

        let w = width.max(1);
        let h = height.max(1);
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: w,
            Height: h,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            Flags: 0,
        };

        let swapchain = factory
            .CreateSwapChainForHwnd(&device, hwnd, &desc, None, None)
            .map_err(|e| format!("创建 DXGI Flip SwapChain 失败: {e}"))?;

        Ok(Self {
            device,
            context,
            swapchain,
            width: w,
            height: h,
        })
    }

    unsafe fn resize(&mut self, new_w: u32, new_h: u32) -> Result<(), String> {
        let w = new_w.max(1);
        let h = new_h.max(1);
        if w == self.width && h == self.height {
            return Ok(());
        }
        self.swapchain
            .ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))
            .map_err(|e| format!("调整 SwapChain 缓冲区失败: {e}"))?;
        self.width = w;
        self.height = h;
        Ok(())
    }

    unsafe fn clear_black(&self, backbuffer: &ID3D11Texture2D) {
        let mut rtv: Option<ID3D11RenderTargetView> = None;
        if self
            .device
            .CreateRenderTargetView(backbuffer, None, Some(&mut rtv))
            .is_ok()
        {
            if let Some(rtv) = rtv {
                self.context
                    .ClearRenderTargetView(&rtv, &[0.0, 0.0, 0.0, 1.0]);
            }
        }
    }
}

fn run_player_thread(media_path: String, kind: WallpaperKind, state: Arc<SharedPlayerState>) {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let should_uninit = hr.is_ok();

        let initial_rect = *state.bounds.lock();
        let hwnd = match create_wallpaper_host_window(initial_rect) {
            Ok(h) => h,
            Err(e) => {
                *state.last_error.lock() = Some(e);
                if should_uninit {
                    CoUninitialize();
                }
                return;
            }
        };

        match attach_window_to_desktop(hwnd, initial_rect) {
            Ok(mode) => *state.mount_mode.lock() = mode,
            Err(e) => {
                *state.last_error.lock() = Some(e);
                let _ = DestroyWindow(hwnd);
                if should_uninit {
                    CoUninitialize();
                }
                return;
            }
        }

        let res = match kind {
            WallpaperKind::Video => run_mf_video_loop(hwnd, &media_path, &state),
            WallpaperKind::Gif => run_gif_loop(hwnd, &media_path, &state),
            WallpaperKind::Image => Ok(()),
        };

        if let Err(err) = res {
            log::error!("Wallpaper player error ({media_path}): {err}");
            *state.last_error.lock() = Some(err);
        }

        let _ = DestroyWindow(hwnd);
        refresh_desktop_surface();

        if should_uninit {
            CoUninitialize();
        }
    }
}

/// Compute normalized source crop and destination rectangle for `TransferVideoFrame`
fn compute_video_transfer_rects(
    fit: FitMode,
    vw: u32,
    vh: u32,
    cw: u32,
    ch: u32,
) -> (MFVideoNormalizedRect, RECT, bool) {
    let vw_f = vw.max(1) as f32;
    let vh_f = vh.max(1) as f32;
    let cw_f = cw.max(1) as f32;
    let ch_f = ch.max(1) as f32;

    let full_src = MFVideoNormalizedRect {
        left: 0.0,
        top: 0.0,
        right: 1.0,
        bottom: 1.0,
    };
    let full_dst = RECT {
        left: 0,
        top: 0,
        right: cw as i32,
        bottom: ch as i32,
    };

    match fit {
        FitMode::Stretch => (full_src, full_dst, false),
        FitMode::Fit => {
            let scale = (cw_f / vw_f).min(ch_f / vh_f);
            let dw = (vw_f * scale).round() as i32;
            let dh = (vh_f * scale).round() as i32;
            let ox = ((cw as i32) - dw) / 2;
            let oy = ((ch as i32) - dh) / 2;
            (
                full_src,
                RECT {
                    left: ox.max(0),
                    top: oy.max(0),
                    right: (ox + dw).min(cw as i32),
                    bottom: (oy + dh).min(ch as i32),
                },
                true,
            )
        }
        FitMode::Fill => {
            let video_aspect = vw_f / vh_f;
            let canvas_aspect = cw_f / ch_f;
            if (video_aspect - canvas_aspect).abs() < 0.001 {
                (full_src, full_dst, false)
            } else if video_aspect > canvas_aspect {
                let keep_w = (canvas_aspect / video_aspect).clamp(0.01, 1.0);
                let mx = (1.0 - keep_w) * 0.5;
                (
                    MFVideoNormalizedRect {
                        left: mx,
                        top: 0.0,
                        right: 1.0 - mx,
                        bottom: 1.0,
                    },
                    full_dst,
                    false,
                )
            } else {
                let keep_h = (video_aspect / canvas_aspect).clamp(0.01, 1.0);
                let my = (1.0 - keep_h) * 0.5;
                (
                    MFVideoNormalizedRect {
                        left: 0.0,
                        top: my,
                        right: 1.0,
                        bottom: 1.0 - my,
                    },
                    full_dst,
                    false,
                )
            }
        }
        FitMode::Center => {
            let src_l = if vw > cw {
                (1.0 - (cw_f / vw_f)) * 0.5
            } else {
                0.0
            };
            let src_t = if vh > ch {
                (1.0 - (ch_f / vh_f)) * 0.5
            } else {
                0.0
            };
            let dst_w = vw.min(cw) as i32;
            let dst_h = vh.min(ch) as i32;
            let ox = ((cw as i32) - dst_w) / 2;
            let oy = ((ch as i32) - dst_h) / 2;
            (
                MFVideoNormalizedRect {
                    left: src_l,
                    top: src_t,
                    right: 1.0 - src_l,
                    bottom: 1.0 - src_t,
                },
                RECT {
                    left: ox,
                    top: oy,
                    right: ox + dst_w,
                    bottom: oy + dst_h,
                },
                dst_w < (cw as i32) || dst_h < (ch as i32),
            )
        }
    }
}

unsafe fn run_mf_video_loop(
    hwnd: HWND,
    media_path: &str,
    state: &Arc<SharedPlayerState>,
) -> Result<(), String> {
    MFStartup(MF_VERSION, 0).map_err(|e| format!("MFStartup 失败: {e}"))?;

    let result = (|| -> Result<(), String> {
        let (_, _, init_w, init_h) = *state.bounds.lock();
        let mut surface = D3dSwapSurface::create(hwnd, init_w.max(1) as u32, init_h.max(1) as u32)?;

        let mut reset_token = 0u32;
        let mut dxgi_mgr: Option<IMFDXGIDeviceManager> = None;
        MFCreateDXGIDeviceManager(&mut reset_token, &mut dxgi_mgr)
            .map_err(|e| format!("MFCreateDXGIDeviceManager 失败: {e}"))?;
        let dxgi_mgr = dxgi_mgr.ok_or("DXGIDeviceManager 为空")?;
        dxgi_mgr
            .ResetDevice(&surface.device, reset_token)
            .map_err(|e| format!("绑定 D3D11 设备到 DXGIManager 失败: {e}"))?;

        let ready_flag = Arc::new(AtomicBool::new(false));
        let ended_flag = Arc::new(AtomicBool::new(false));
        let error_flag = Arc::new(AtomicBool::new(false));

        let notify: IMFMediaEngineNotify = MediaEngineCallback {
            ready: ready_flag.clone(),
            ended: ended_flag.clone(),
            errored: error_flag.clone(),
        }
        .into();

        let mut attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attrs, 3)
            .map_err(|e| format!("MFCreateAttributes 失败: {e}"))?;
        let attrs = attrs.ok_or("MediaEngine 属性容器为空")?;

        attrs
            .SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)
            .map_err(|e| format!("设置 MediaEngine 回调失败: {e}"))?;
        attrs
            .SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &dxgi_mgr)
            .map_err(|e| format!("设置 MediaEngine DXGI 失败: {e}"))?;
        attrs
            .SetUINT32(
                &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
            )
            .map_err(|e| format!("设置视频输出像素格式失败: {e}"))?;

        let factory: IMFMediaEngineClassFactory =
            CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("创建 IMFMediaEngineClassFactory 失败: {e}"))?;

        let engine: IMFMediaEngine = factory
            .CreateInstance(0, &attrs)
            .map_err(|e| format!("创建 IMFMediaEngine 实例失败: {e}"))?;

        let _ = engine.SetLoop(true);
        let _ = engine.SetAutoPlay(true);

        // Apply initial mute & volume before playback starts
        let init_audio = state.audio_enabled.load(Ordering::Acquire);
        let init_vol = state.volume.load(Ordering::Acquire);
        let _ = engine.SetMuted(!init_audio);
        let _ = engine.SetVolume((init_vol as f64 / 100.0).clamp(0.0, 1.0));
        let mut applied_audio = init_audio;
        let mut applied_vol = init_vol;

        let clean_path = media_path.trim_start_matches(r"\\?\");
        let bstr_url = BSTR::from(clean_path);
        engine
            .SetSource(&bstr_url)
            .map_err(|e| format!("加载视频源失败: {e}"))?;
        let _ = engine.Load();
        let _ = engine.Play();

        let mut engine_paused = false;
        let mut rendered_first_frame = false;
        let border_black = MFARGB {
            rgbBlue: 0,
            rgbGreen: 0,
            rgbRed: 0,
            rgbAlpha: 255,
        };

        while !state.stop.load(Ordering::Acquire) {
            pump_thread_messages();

            if error_flag.load(Ordering::Acquire) {
                let _ = engine.Shutdown();
                return Err("视频解码器无法播放该文件（可能缺少编码器或文件损坏）".to_string());
            }

            // Re-attach if Explorer restarted
            if state.remount_requested.swap(false, Ordering::AcqRel) {
                let rect = *state.bounds.lock();
                if let Ok(mode) = attach_window_to_desktop(hwnd, rect) {
                    *state.mount_mode.lock() = mode;
                }
                let _ = surface.resize(rect.2.max(1) as u32, rect.3.max(1) as u32);
                state.force_redraw.store(true, Ordering::Release);
            }

            // Resize if monitor resolution/arrangement changed
            if state.bounds_dirty.swap(false, Ordering::AcqRel) {
                let rect = *state.bounds.lock();
                update_attached_window_bounds(hwnd, rect);
                let _ = surface.resize(rect.2.max(1) as u32, rect.3.max(1) as u32);
                state.force_redraw.store(true, Ordering::Release);
            }

            // Sync live audio mute & volume changes instantaneously
            let want_audio = state.audio_enabled.load(Ordering::Acquire);
            let want_vol = state.volume.load(Ordering::Acquire);
            if want_audio != applied_audio {
                let _ = engine.SetMuted(!want_audio);
                applied_audio = want_audio;
            }
            if want_vol != applied_vol {
                let _ = engine.SetVolume((want_vol as f64 / 100.0).clamp(0.0, 1.0));
                applied_vol = want_vol;
            }

            // Replay safeguard if stream hit EOS despite SetLoop(true)
            if ended_flag.swap(false, Ordering::AcqRel) {
                let _ = engine.SetCurrentTime(0.0);
                if !engine_paused {
                    let _ = engine.Play();
                }
            }

            // Only enter pause sleep AFTER we have drawn at least the very first video frame,
            // ensuring the wallpaper surface is never left unpainted.
            let want_paused = state.effective_paused.load(Ordering::Acquire);
            if rendered_first_frame && want_paused {
                if !engine_paused {
                    let _ = engine.Pause();
                    engine_paused = true;
                }
                std::thread::sleep(Duration::from_millis(45));
                continue;
            } else if engine_paused && !want_paused {
                let _ = engine.Play();
                engine_paused = false;
            }

            if ready_flag.load(Ordering::Acquire) && engine.HasVideo().as_bool() {
                let tick_pts = engine.OnVideoStreamTick().unwrap_or(i64::MIN);
                let has_new_frame = tick_pts != i64::MIN;
                let forced = state.force_redraw.swap(false, Ordering::AcqRel);

                if has_new_frame || (forced && rendered_first_frame) {
                    let mut vw = 0u32;
                    let mut vh = 0u32;
                    let _ = engine.GetNativeVideoSize(Some(&mut vw), Some(&mut vh));
                    if vw > 0 && vh > 0 {
                        if let Ok(backbuffer) = surface.swapchain.GetBuffer::<ID3D11Texture2D>(0) {
                            let fit = u8_to_fit(state.fit_mode.load(Ordering::Acquire));
                            let (src_norm, dst_rc, needs_clear) = compute_video_transfer_rects(
                                fit,
                                vw,
                                vh,
                                surface.width,
                                surface.height,
                            );
                            if needs_clear {
                                surface.clear_black(&backbuffer);
                            }
                            if engine
                                .TransferVideoFrame(
                                    &backbuffer,
                                    Some(&src_norm),
                                    &dst_rc,
                                    Some(&border_black),
                                )
                                .is_ok()
                            {
                                let _ = surface.swapchain.Present(1, DXGI_PRESENT(0));
                                rendered_first_frame = true;
                            }
                        }
                    }
                }
            }

            let fps = state.target_fps.load(Ordering::Acquire).clamp(15, 120);
            let frame_budget = Duration::from_micros(1_000_000 / (fps as u64));
            // Short sleep when waiting for next tick; Present(1) handles VSync pacing when rendering
            std::thread::sleep(frame_budget / 2);
        }

        let _ = engine.Pause();
        let _ = engine.Shutdown();
        Ok(())
    })();

    let _ = MFShutdown();
    result
}

struct PreparedGifFrame {
    bgra: Vec<u8>,
    delay: Duration,
}

unsafe fn run_gif_loop(
    hwnd: HWND,
    gif_path: &str,
    state: &Arc<SharedPlayerState>,
) -> Result<(), String> {
    let file = File::open(Path::new(gif_path))
        .map_err(|e| format!("无法打开 GIF 文件: {e}"))?;
    let decoder = GifDecoder::new(BufReader::new(file))
        .map_err(|e| format!("解析 GIF 动图失败: {e}"))?;
    let raw_frames = decoder
        .into_frames()
        .collect_frames()
        .map_err(|e| format!("解码 GIF 动画帧失败: {e}"))?;

    if raw_frames.is_empty() {
        return Err("GIF 文件不包含任何画面帧".to_string());
    }

    let (_, _, init_w, init_h) = *state.bounds.lock();
    let mut surface = D3dSwapSurface::create(hwnd, init_w.max(1) as u32, init_h.max(1) as u32)?;

    // Keep source RGBA frames and re-compose to monitor BGRA buffer on demand
    let source_frames: Vec<(image::DynamicImage, Duration)> = raw_frames
        .into_iter()
        .map(|f| {
            let (num, denom) = f.delay().numer_denom_ms();
            let ms = if denom == 0 {
                80
            } else {
                (num / denom).max(20) as u64
            };
            (
                image::DynamicImage::ImageRgba8(f.into_buffer()),
                Duration::from_millis(ms),
            )
        })
        .collect();

    let rebuild_scaled_frames =
        |w: u32, h: u32, fit: FitMode| -> Vec<PreparedGifFrame> {
            source_frames
                .iter()
                .map(|(img, delay)| {
                    let composed =
                        crate::engine::image_wallpaper::compose_image_for_monitor(img, w, h, fit);
                    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
                    for px in composed.as_raw().chunks_exact(4) {
                        bgra.push(px[2]);
                        bgra.push(px[1]);
                        bgra.push(px[0]);
                        bgra.push(255);
                    }
                    PreparedGifFrame {
                        bgra,
                        delay: *delay,
                    }
                })
                .collect()
        };

    let mut cur_fit = u8_to_fit(state.fit_mode.load(Ordering::Acquire));
    let mut frames = rebuild_scaled_frames(surface.width, surface.height, cur_fit);
    let mut frame_idx = 0usize;
    let mut rendered_once = false;
    let mut next_tick = Instant::now();

    while !state.stop.load(Ordering::Acquire) {
        pump_thread_messages();

        if state.remount_requested.swap(false, Ordering::AcqRel) {
            let rect = *state.bounds.lock();
            if let Ok(mode) = attach_window_to_desktop(hwnd, rect) {
                *state.mount_mode.lock() = mode;
            }
            let _ = surface.resize(rect.2.max(1) as u32, rect.3.max(1) as u32);
            frames = rebuild_scaled_frames(surface.width, surface.height, cur_fit);
            state.force_redraw.store(true, Ordering::Release);
        }

        let want_fit = u8_to_fit(state.fit_mode.load(Ordering::Acquire));
        if state.bounds_dirty.swap(false, Ordering::AcqRel) || want_fit != cur_fit {
            let rect = *state.bounds.lock();
            update_attached_window_bounds(hwnd, rect);
            let _ = surface.resize(rect.2.max(1) as u32, rect.3.max(1) as u32);
            cur_fit = want_fit;
            frames = rebuild_scaled_frames(surface.width, surface.height, cur_fit);
            state.force_redraw.store(true, Ordering::Release);
        }

        if rendered_once && state.effective_paused.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(50));
            next_tick = Instant::now();
            continue;
        }

        let now = Instant::now();
        let forced = state.force_redraw.swap(false, Ordering::AcqRel);
        if now >= next_tick || forced || !rendered_once {
            let frame = &frames[frame_idx % frames.len()];
            if let Ok(backbuffer) = surface.swapchain.GetBuffer::<ID3D11Texture2D>(0) {
                let mut desc = D3D11_TEXTURE2D_DESC::default();
                backbuffer.GetDesc(&mut desc);
                if desc.Width == surface.width && desc.Height == surface.height {
                    let tex_desc = D3D11_TEXTURE2D_DESC {
                        Width: surface.width,
                        Height: surface.height,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: 0,
                        CPUAccessFlags: 0,
                        MiscFlags: 0,
                    };
                    let init_data = windows::Win32::Graphics::Direct3D11::D3D11_SUBRESOURCE_DATA {
                        pSysMem: frame.bgra.as_ptr().cast(),
                        SysMemPitch: surface.width * 4,
                        SysMemSlicePitch: 0,
                    };
                    let mut staging_tex: Option<ID3D11Texture2D> = None;
                    if surface
                        .device
                        .CreateTexture2D(&tex_desc, Some(&init_data), Some(&mut staging_tex))
                        .is_ok()
                    {
                        if let Some(src_tex) = staging_tex {
                            surface.context.CopyResource(&backbuffer, &src_tex);
                            let _ = surface.swapchain.Present(1, DXGI_PRESENT(0));
                            rendered_once = true;
                        }
                    }
                }
            }
            next_tick = Instant::now() + frame.delay;
            if !forced {
                frame_idx = (frame_idx + 1) % frames.len();
            }
        } else {
            let remain = next_tick.saturating_duration_since(now);
            std::thread::sleep(remain.min(Duration::from_millis(25)));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_transfer_rects_fill_crops_ultrawide_properly() {
        // 21:9 video (2520x1080) onto 16:9 monitor (1920x1080) -> crops left/right symmetrically
        let (src, dst, clear) = compute_video_transfer_rects(FitMode::Fill, 2520, 1080, 1920, 1080);
        assert!(!clear);
        assert_eq!(dst.right, 1920);
        assert_eq!(dst.bottom, 1080);
        assert!(src.left > 0.10 && src.left < 0.13);
        assert!((src.left + src.right - 1.0).abs() < 1e-5);
        assert_eq!(src.top, 0.0);
        assert_eq!(src.bottom, 1.0);
    }

    #[test]
    fn video_transfer_rects_fit_letterboxes_portrait_video() {
        // 9:16 portrait video (1080x1920) onto 16:9 monitor (1920x1080)
        let (src, dst, clear) = compute_video_transfer_rects(FitMode::Fit, 1080, 1920, 1920, 1080);
        assert!(clear);
        assert_eq!(src.left, 0.0);
        assert_eq!(src.right, 1.0);
        assert_eq!(dst.top, 0);
        assert_eq!(dst.bottom, 1080);
        assert!(dst.left > 600 && dst.right < 1320);
    }
}

