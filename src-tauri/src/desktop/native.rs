// Per-zone pairs in the transparent padding. No text pixels, screenshots,
// or per-task measurements. Order is date/title, controls, content.
#[cfg(windows)]
fn sample_offsets(
    width: i32,
    height: i32,
    dpi: u32,
    expanded: bool,
) -> Option<[[(i32, i32); 2]; 3]> {
    if width < 12 || height < 10 {
        return None;
    }
    let px = |dip: i32| (dip * dpi.max(96) as i32 + 48) / 96;
    let header_y = px(if expanded { 32 } else { 15 }).min(height / 2);
    let title_x = px(if expanded { 58 } else { 20 }).min(width / 3);
    let controls_x = width - 1 - px(if expanded { 72 } else { 36 }).min(width / 3);
    let list_top = px(if expanded { 64 } else { 28 }).min(height - 4);
    let list_y = list_top + (height - list_top) / 2;
    Some([
        [(2, header_y), (title_x, 1)],
        [(width - 3, header_y), (controls_x, 1)],
        [(2, list_y), (width - 3, list_y)],
    ])
}

#[cfg(windows)]
fn zone_level(pair: [Option<u8>; 2]) -> Option<u8> {
    match pair {
        // A split between black and white lands in the filter's neutral band.
        [Some(a), Some(b)] => Some(u8::midpoint(a, b)),
        [a, b] => a.or(b),
    }
}

pub(super) type Brightness = [Option<u8>; 3];

#[cfg(windows)]
pub fn background_brightness(window: &tauri::WebviewWindow, expanded: bool) -> Option<Brightness> {
    use windows_sys::Win32::{
        Foundation::{POINT, RECT},
        Graphics::Gdi::{ClientToScreen, GetDC, GetPixel, ReleaseDC},
        UI::{
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{GetClientRect, IsIconic, IsWindowVisible},
        },
    };
    let hwnd = window.hwnd().ok()?.0 as _;
    let mut rect = RECT::default();
    let mut origin = POINT::default();
    // All regions share one desktop DC and one IPC reply. Coordinates are
    // bounded by the native client area, including at non-default DPI.
    unsafe {
        if IsWindowVisible(hwnd) == 0
            || IsIconic(hwnd) != 0
            || GetClientRect(hwnd, &mut rect) == 0
            || ClientToScreen(hwnd, &mut origin) == 0
        {
            return None;
        }
        let points = sample_offsets(rect.right, rect.bottom, GetDpiForWindow(hwnd), expanded)?;
        let dc = GetDC(std::ptr::null_mut());
        if dc.is_null() {
            return None;
        }
        let levels = points.map(|pair| {
            zone_level(pair.map(|(x, y)| {
                let rgb = GetPixel(dc, origin.x + x, origin.y + y);
                if rgb == u32::MAX {
                    return None;
                }
                let r = rgb & 255;
                let g = (rgb >> 8) & 255;
                let b = (rgb >> 16) & 255;
                Some(((54 * r + 183 * g + 19 * b) >> 8) as u8)
            }))
        });
        ReleaseDC(std::ptr::null_mut(), dc);
        Some(levels)
    }
}

#[cfg(all(test, windows))]
mod contrast_tests {
    use super::*;
    #[test]
    fn six_gutter_samples_cover_the_three_regions_at_any_size() {
        assert!(sample_offsets(0, 0, 96, true).is_none());
        for (w, h, dpi, expanded) in [
            (120, 44, 96, false),
            (720, 200, 144, false),
            (288, 122, 96, true),
            (576, 1500, 192, true),
        ] {
            let zones = sample_offsets(w, h, dpi, expanded).unwrap();
            for (x, y) in zones.into_iter().flatten() {
                assert!((0..w).contains(&x) && (0..h).contains(&y));
                assert!(x < 6 || x >= w - 6 || y < 3 || y >= h - 3);
            }
            assert!(zones[0].iter().all(|&(x, _)| x < w / 2));
            assert!(zones[1].iter().all(|&(x, _)| x > w / 2));
            assert!(zones[2].iter().all(|&(_, y)| y > zones[0][0].1));
        }
    }
    #[test]
    fn split_regions_are_neutral_and_missing_pixels_only_affect_their_region() {
        assert_eq!(zone_level([Some(0), Some(255)]), Some(127));
        assert_eq!(zone_level([Some(255), Some(255)]), Some(255));
        assert_eq!(zone_level([None, Some(32)]), Some(32));
        assert_eq!(zone_level([None, None]), None);
    }
}

#[cfg(not(windows))]
pub fn background_brightness(_: &tauri::WebviewWindow, _: bool) -> Option<Brightness> {
    None
}

/// Per-element opacity is handled by the transparent WebView. Only the
/// separate input-only unlock window needs a native alpha override.
pub fn widget_style(window: &tauri::WebviewWindow, locked: bool) -> tauri::Result<()> {
    on_window_thread(window, move |target| {
        target.set_ignore_cursor_events(locked)?;
        target.set_focusable(!locked)
    })
}
#[cfg(windows)]
static FULLSCREEN_EVENTS: std::sync::OnceLock<std::sync::Mutex<std::sync::mpsc::SyncSender<()>>> =
    std::sync::OnceLock::new();
/// Delivered on the hook thread and only forwards the fact that some window
/// changed; reading the actual state happens once per burst on that thread.
#[cfg(windows)]
unsafe extern "system" fn fullscreen_event(
    _hook: windows_sys::Win32::UI::Accessibility::HWINEVENTHOOK,
    _event: u32,
    _window: windows_sys::Win32::Foundation::HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    if object != 0 || child != 0 {
        return;
    }
    if let Some(lock) = FULLSCREEN_EVENTS.get() {
        if let Ok(sender) = lock.lock() {
            let _ = sender.try_send(());
        }
    }
}
/// Subscribe to foreground switches and window resize/move events instead of
/// polling. The returned receiver fires on every interesting window change, so
/// the caller can read the full-screen state only when something happened. The
/// hook thread blocks in its message loop and costs nothing while idle.
#[cfg(windows)]
pub fn fullscreen_events() -> std::sync::mpsc::Receiver<()> {
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    let _ = FULLSCREEN_EVENTS.set(std::sync::Mutex::new(sender));
    let _ = std::thread::Builder::new()
        .name("taskdock-fullscreen".into())
        .spawn(|| unsafe {
            use windows_sys::Win32::UI::{
                Accessibility::SetWinEventHook,
                WindowsAndMessaging::{
                    DispatchMessageW, GetMessageW, EVENT_OBJECT_LOCATIONCHANGE,
                    EVENT_SYSTEM_FOREGROUND, MSG, WINEVENT_OUTOFCONTEXT,
                },
            };
            let foreground = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                std::ptr::null_mut(),
                Some(fullscreen_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
            let moved = SetWinEventHook(
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_LOCATIONCHANGE,
                std::ptr::null_mut(),
                Some(fullscreen_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
            if foreground.is_null() || moved.is_null() {
                log::warn!("Windows fullscreen event hook unavailable");
            }
            if foreground.is_null() || moved.is_null() {
                // Degraded mode only. Keep the normal path entirely event driven.
                std::thread::spawn(|| loop {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    if let Some(lock) = FULLSCREEN_EVENTS.get() {
                        if let Ok(sender) = lock.lock() {
                            if matches!(
                                sender.try_send(()),
                                Err(std::sync::mpsc::TrySendError::Disconnected(_))
                            ) {
                                break;
                            }
                        }
                    }
                });
            }
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
                DispatchMessageW(&message);
            }
        });
    receiver
}
#[cfg(not(windows))]
pub fn fullscreen_events() -> std::sync::mpsc::Receiver<()> {
    std::sync::mpsc::channel().1
}
/// Compare the visible client area in physical screen coordinates. The outer
/// rectangle includes invisible resize borders on maximized Windows apps.
#[cfg(windows)]
pub fn fullscreen_foreground(widget: &tauri::WebviewWindow) -> Option<bool> {
    use windows_sys::Win32::{
        Foundation::{POINT, RECT},
        Graphics::Gdi::{
            ClientToScreen, GetMonitorInfoW, MonitorFromWindow, MONITORINFO,
            MONITOR_DEFAULTTONEAREST,
        },
        UI::WindowsAndMessaging::{
            GetClassNameW, GetClientRect, GetForegroundWindow, GetWindowLongW,
            GetWindowThreadProcessId, IsIconic, IsWindowVisible, GWL_STYLE, WS_CAPTION,
            WS_MAXIMIZE, WS_POPUP, WS_THICKFRAME,
        },
    };
    let owner = widget.hwnd().ok()?.0 as windows_sys::Win32::Foundation::HWND;
    // SAFETY: only query Win32 handles and write to local initialized buffers.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == std::process::id() || IsIconic(hwnd) != 0 || IsWindowVisible(hwnd) == 0 {
            return Some(false);
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() || monitor != MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST) {
            return Some(false);
        }
        let mut class = [0u16; 64];
        let length = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        let class = String::from_utf16_lossy(&class[..length.max(0) as usize]);
        if matches!(
            class.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return Some(false);
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let mut client = RECT::default();
        let mut origin = POINT::default();
        if GetMonitorInfoW(monitor, &mut info) == 0
            || GetClientRect(hwnd, &mut client) == 0
            || ClientToScreen(hwnd, &mut origin) == 0
        {
            return None;
        }
        let screen = info.rcMonitor;
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        // A maximized framed window can cover the monitor with auto-hide enabled.
        let framed_maximized = style & WS_MAXIMIZE != 0
            && style & WS_POPUP == 0
            && (style & WS_CAPTION == WS_CAPTION || style & WS_THICKFRAME != 0);
        let covers_screen = origin.x <= screen.left + 2
            && origin.y <= screen.top + 2
            && origin.x + client.right >= screen.right - 2
            && origin.y + client.bottom >= screen.bottom - 2;
        // A maximized custom frame can briefly span the monitor when the
        // taskbar moves. Only trust a presentation signal for that ambiguous case.
        if covers_screen && framed_maximized {
            use windows_sys::Win32::UI::Shell::{
                SHQueryUserNotificationState, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
            };
            let mut state = 0;
            return Some(
                SHQueryUserNotificationState(&mut state) >= 0
                    && matches!(state, QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE),
            );
        }
        Some(covers_screen)
    }
}
#[cfg(not(windows))]
pub fn fullscreen_foreground(_: &tauri::WebviewWindow) -> Option<bool> {
    Some(false)
}

/// Re-assert the configured topmost state only when the live window disagrees.
/// Rewriting GWL_EXSTYLE for the layered/cursor flags can drop WS_EX_TOPMOST, and
/// the startup apply can run before the widget window exists, so the state is
/// checked here instead of assuming the earlier call still holds.
pub fn ensure_topmost(window: &tauri::WebviewWindow, topmost: bool) -> tauri::Result<()> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetWindowLongW, SetWindowPos, GWL_EXSTYLE, HWND_NOTOPMOST, HWND_TOPMOST,
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, WS_EX_TOPMOST,
        };
        let hwnd = window.hwnd()?.0 as windows_sys::Win32::Foundation::HWND;
        // SAFETY: the handle belongs to this process's own widget window and is
        // only read, never modified here.
        let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) };
        let is_topmost = (style as u32 & WS_EX_TOPMOST) != 0;
        if is_topmost == topmost {
            return Ok(());
        }
        // Tao can cache a requested level even after Windows drops the live flag.
        return on_window_thread(window, move |target| {
            let hwnd = target.hwnd()?.0 as windows_sys::Win32::Foundation::HWND;
            let level = if topmost {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            };
            let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER;
            // SAFETY: change only the stacking band of our own live window.
            if unsafe { SetWindowPos(hwnd, level, 0, 0, 0, 0, flags) } == 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(())
        });
    }
    #[cfg(not(windows))]
    window.set_always_on_top(topmost)
}
/// Suppress composition without changing visibility, activation or z-order.
#[cfg(windows)]
pub fn cloak(window: &tauri::WebviewWindow, hidden: bool) -> tauri::Result<()> {
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
    let hwnd = window.hwnd()?.0 as windows_sys::Win32::Foundation::HWND;
    let value = i32::from(hidden);
    // SAFETY: this is our own top-level HWND and a live Win32 BOOL.
    let result = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_CLOAK as u32,
            std::ptr::addr_of!(value).cast(),
            std::mem::size_of_val(&value) as u32,
        )
    };
    if result < 0 {
        return Err(std::io::Error::other(format!("DWM cloak failed: {result:#x}")).into());
    }
    Ok(())
}

/// Show through Tao even when activation is suppressed. SWP_SHOWWINDOW alone
/// leaves Tao's visibility flag unset, so the next style change (including
/// lock/unlock) issues SW_HIDE and loses the unlock target.
pub fn show_widget(window: &tauri::WebviewWindow, suppressed: bool) -> tauri::Result<()> {
    #[cfg(windows)]
    if suppressed {
        return on_window_thread(window, |target| {
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                GetWindowLongW, GWL_EXSTYLE, WS_EX_NOACTIVATE,
            };
            let hwnd = target.hwnd()?.0 as _;
            // Locked widgets and reminder capsules must remain non-activating.
            let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
            if style & WS_EX_NOACTIVATE != 0 || target.is_visible()? {
                return target.show();
            }
            target.set_focusable(false)?;
            let shown = target.show();
            let restored = target.set_focusable(true);
            shown.and(restored)
        });
    }
    #[cfg(not(windows))]
    let _ = suppressed;
    window.show()
}

pub fn lock_control_style(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    on_window_thread(window, move |target| {
        target.set_focusable(false)?;
        // Input-only hotspot. Alpha=0 makes Win32 pass mouse input through;
        // the minimum nonzero alpha keeps the whole button clickable. The
        // visible icon is drawn once by the widget at its configured opacity.
        layered_alpha(target, 1)
    })
}
pub(super) fn on_window_thread(
    window: &tauri::WebviewWindow,
    operation: impl FnOnce(&tauri::WebviewWindow) -> tauri::Result<()> + Send + 'static,
) -> tauri::Result<()> {
    let target = window.clone();
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    window.run_on_main_thread(move || {
        let result = operation(&target);
        let _ = send.send(result.map_err(|e: tauri::Error| e.to_string()));
    })?;
    receive
        .recv()
        .map_err(std::io::Error::other)?
        .map_err(|e| std::io::Error::other(e).into())
}

#[cfg(windows)]
fn layered_alpha(window: &tauri::WebviewWindow, alpha: u8) -> tauri::Result<()> {
    use windows_sys::Win32::{
        Foundation::{GetLastError, SetLastError},
        UI::WindowsAndMessaging::{
            GetWindowLongW, SetLayeredWindowAttributes, SetWindowLongW, GWL_EXSTYLE, LWA_ALPHA,
            WS_EX_LAYERED,
        },
    };
    let hwnd = window.hwnd()?.0 as windows_sys::Win32::Foundation::HWND;
    // SAFETY: this is the live native HWND obtained from our widget. Only its
    // layered alpha/style are changed, never another process or arbitrary handle.
    unsafe {
        SetLastError(0);
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        if style == 0 && GetLastError() != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        SetLastError(0);
        if SetWindowLongW(hwnd, GWL_EXSTYLE, style | WS_EX_LAYERED as i32) == 0
            && GetLastError() != 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
        if SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA) == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
    }
    Ok(())
}
#[cfg(not(windows))]
fn layered_alpha(_window: &tauri::WebviewWindow, _alpha: u8) -> tauri::Result<()> {
    Ok(())
}

#[cfg(windows)]
mod glass_frame {
    use windows_sys::Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn},
        UI::{
            HiDpi::GetDpiForWindow,
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    };

    // Keep WS_THICKFRAME for native resize. The widget has no taskbar or
    // minimize action, unlike the tool windows with custom caption buttons.
    const WIDGET: usize = 1 << 8;
    fn frame_bits(widget: bool) -> u32 {
        if widget {
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX
        } else {
            WS_CAPTION
        }
    }

    // CSS clips the WebView, but the system blur covers the entire HWND.
    unsafe fn clip(hwnd: HWND, radius: usize) {
        if radius == 0 || IsIconic(hwnd) != 0 {
            return;
        }
        let mut bounds = RECT::default();
        if GetWindowRect(hwnd, &mut bounds) == 0 {
            return;
        }
        let diameter = (2 * radius as i32 * GetDpiForWindow(hwnd).max(96) as i32 + 48) / 96;
        let region = CreateRoundRectRgn(
            0,
            0,
            bounds.right - bounds.left + 1,
            bounds.bottom - bounds.top + 1,
            diameter,
            diameter,
        );
        // Windows owns the region only after a successful call.
        if !region.is_null() && SetWindowRgn(hwnd, region, 1) == 0 {
            DeleteObject(region);
        }
    }

    unsafe extern "system" fn frame(
        hwnd: HWND,
        msg: u32,
        wp: usize,
        lp: isize,
        id: usize,
        data: usize,
    ) -> isize {
        let radius = data & 0xff;
        match msg {
            // SetWindowRgn can trigger non-client painting even without
            // WS_CAPTION. Keep Tao's focus handling but suppress the repaint.
            WM_NCPAINT => return 0,
            WM_NCACTIVATE => return DefSubclassProc(hwnd, msg, wp, -1),
            WM_STYLECHANGING if wp as i32 == GWL_STYLE && lp != 0 => {
                // Tao rewrites the style when resizing or locking the widget.
                (*(lp as *mut STYLESTRUCT)).styleNew &= !frame_bits(data & WIDGET != 0);
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(hwnd, Some(frame), id);
            }
            _ => {}
        }
        let result = DefSubclassProc(hwnd, msg, wp, lp);
        if matches!(msg, WM_SIZE | WM_DPICHANGED) && radius != 0 {
            thread_local! {
                static CLIPPING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
            }
            if !CLIPPING.replace(true) {
                clip(hwnd, radius);
                CLIPPING.set(false);
            }
        }
        result
    }

    pub fn apply(hwnd: HWND, radius: u8, widget: bool) -> tauri::Result<()> {
        // Called on the HWND owner thread for frameless windows only.
        unsafe {
            let data = radius as usize | if widget { WIDGET } else { 0 };
            if SetWindowSubclass(hwnd, Some(frame), 0x5446, data) == 0 {
                return Err(std::io::Error::other("cannot attach glass frame").into());
            }
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            let bits = frame_bits(widget);
            if style & bits != 0 {
                SetWindowLongW(hwnd, GWL_STYLE, (style & !bits) as i32);
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            if widget && radius == 0 {
                SetWindowRgn(hwnd, std::ptr::null_mut(), 1);
            } else {
                clip(hwnd, radius as usize);
            }
        }
        Ok(())
    }
}

pub fn material(window: &tauri::WebviewWindow, enabled: bool, radius: u8) -> bool {
    #[cfg(windows)]
    {
        match on_window_thread(window, move |target| {
            glass_frame::apply(target.hwnd()?.0 as _, radius, target.label() == "widget")?;
            set_backdrop(target, enabled).or_else(|error| {
                log::debug!("System backdrop unavailable: {error}");
                set_legacy_blur(target, enabled)
            })
        }) {
            Ok(()) => return true,
            Err(error) => {
                log::warn!("Could not change {} blur: {error}", window.label());
                return false;
            }
        }
    }
    #[cfg(not(windows))]
    {
        use tauri::window::{Effect, EffectsBuilder};
        let effects = enabled.then(|| EffectsBuilder::new().effect(Effect::Acrylic).build());
        if let Err(error) = window.set_effects(effects) {
            log::warn!("could not dispatch acrylic change: {error}");
            return false;
        }
        true
    }
}

#[cfg(windows)]
fn set_legacy_blur(window: &tauri::WebviewWindow, enabled: bool) -> tauri::Result<()> {
    use windows_sys::Win32::{
        Foundation::HWND,
        System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
    };
    #[repr(C)]
    struct AccentPolicy {
        state: i32,
        flags: u32,
        color: u32,
        animation: u32,
    }
    #[repr(C)]
    struct Attribute {
        kind: i32,
        policy: *mut AccentPolicy,
        size: usize,
    }
    type SetAttribute = unsafe extern "system" fn(HWND, *mut Attribute) -> i32;
    // Windows 10 blur-behind leaves tint and opacity to the WebView.
    const ACCENT_ENABLE_BLURBEHIND: i32 = 3;
    const WCA_ACCENT_POLICY: i32 = 19;
    let mut policy = AccentPolicy {
        state: if enabled { ACCENT_ENABLE_BLURBEHIND } else { 0 },
        flags: 2,
        color: 0,
        animation: 0,
    };
    let mut attr = Attribute {
        kind: WCA_ACCENT_POLICY,
        policy: &mut policy,
        size: std::mem::size_of::<AccentPolicy>(),
    };
    let hwnd = window.hwnd()?.0 as HWND;
    // user32 is already loaded by the window. Resolve this optional export at runtime.
    unsafe {
        let module = GetModuleHandleW(windows_sys::w!("user32.dll"));
        if module.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        let proc = GetProcAddress(module, c"SetWindowCompositionAttribute".as_ptr().cast())
            .ok_or_else(std::io::Error::last_os_error)?;
        let set: SetAttribute = std::mem::transmute(proc);
        if set(hwnd, &mut attr) == 0 {
            return Err(std::io::Error::other("Windows rejected the blur policy").into());
        }
    }
    log::info!("Windows legacy {} blur applied: {enabled}", window.label());
    Ok(())
}

#[cfg(windows)]
fn set_backdrop(window: &tauri::WebviewWindow, enabled: bool) -> tauri::Result<()> {
    use windows_sys::Win32::{
        Graphics::Dwm::{
            DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMSBT_NONE,
            DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
        },
        UI::Controls::MARGINS,
    };
    let hwnd = window.hwnd()?.0 as windows_sys::Win32::Foundation::HWND;
    let mode = if enabled {
        DWMSBT_TRANSIENTWINDOW
    } else {
        DWMSBT_NONE
    };
    let margin = if enabled { -1 } else { 0 };
    let margins = MARGINS {
        cxLeftWidth: margin,
        cxRightWidth: margin,
        cyTopHeight: margin,
        cyBottomHeight: margin,
    };
    // DWM composes the material through the extended frame of this frameless HWND.
    let result = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE as u32,
            std::ptr::addr_of!(mode).cast(),
            std::mem::size_of_val(&mode) as u32,
        )
    };
    if result < 0 {
        return Err(std::io::Error::other(format!("system backdrop HRESULT {result:#x}")).into());
    }
    let result = unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) };
    if result < 0 {
        return Err(std::io::Error::other(format!("frame extension HRESULT {result:#x}")).into());
    }
    Ok(())
}
