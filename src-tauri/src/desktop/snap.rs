use tauri::WebviewWindow;

// During a resize, preserve only the edge the window was aligned to before
// its size changed. A Shift-drop merely near an edge must remain free.
fn axis(
    pos: i32,
    old: i32,
    new: i32,
    start: i32,
    span: i32,
    gap: i32,
    prior_gap: i32,
    tolerance: i32,
) -> i32 {
    let space = (span - new).max(0);
    let inset = gap.min(space / 2);
    let left = pos - start;
    let right = span - left - old;
    let near = left.min(right);
    if near < 0 && old != 0 {
        // A Shift-drop may intentionally straddle the work area. Keep the
        // title reachable when automatic layout shrinks the window.
        return pos.clamp(start - (new - 40).max(0), start + (span - 40).max(0));
    }
    if (near - prior_gap).abs() <= tolerance {
        if left <= right {
            start + inset
        } else {
            start + space - inset
        }
    } else {
        pos.clamp(start, start + space)
    }
}

pub fn target(
    w: &WebviewWindow,
    gap_dip: Option<u8>,
    size: Option<(f64, f64)>,
    previous_gap: Option<u8>,
) -> tauri::Result<Option<(i32, i32)>> {
    let Some(gap_dip) = gap_dip else {
        return Ok(None);
    };
    let Some(m) = w.current_monitor()? else {
        return Ok(None);
    };
    let a = m.work_area();
    let scale = m.scale_factor();
    let px = |n: f64| (n * scale).round() as i32;
    let p = w.outer_position()?;
    let old = w.outer_size()?;
    let gap = px(gap_dip.into());
    let prior = previous_gap.map_or(gap, |old| px(old.into()));
    let tolerance = if size.is_none() && previous_gap.is_none() {
        px(16.0)
    } else {
        px(2.0)
    };
    let (width, height) = size
        .map(|(x, y)| (px(x), px(y)))
        .unwrap_or((old.width as i32, old.height as i32));
    Ok(Some((
        axis(
            p.x,
            old.width as i32,
            width,
            a.position.x,
            a.size.width as i32,
            gap,
            prior,
            tolerance,
        ),
        axis(
            p.y,
            old.height as i32,
            height,
            a.position.y,
            a.size.height as i32,
            gap,
            prior,
            tolerance,
        ),
    )))
}

#[cfg(windows)]
pub fn configure(w: &WebviewWindow, gap: Option<u8>) -> tauri::Result<()> {
    use windows_sys::Win32::UI::Shell::SetWindowSubclass;
    super::native::on_window_thread(w, move |target| {
        let hwnd = target.hwnd()?.0;
        // Same ID updates the existing handler. The payload is an integer,
        // never a pointer into the application or the settings store.
        let payload = gap.map_or(0, |g| g as usize + 1);
        if unsafe { SetWindowSubclass(hwnd as _, Some(moving), 0x5444, payload) } == 0 {
            return Err(std::io::Error::other("cannot attach widget snap handler").into());
        }
        Ok(())
    })
}

#[cfg(windows)]
unsafe extern "system" fn moving(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wp: usize,
    lp: isize,
    id: usize,
    payload: usize,
) -> isize {
    use windows_sys::Win32::{
        Foundation::{POINT, RECT},
        Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST},
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SHIFT},
            Shell::{DefSubclassProc, RemoveWindowSubclass},
            WindowsAndMessaging::{
                GetCursorPos, SWP_NOMOVE, SWP_NOSIZE, WINDOWPOS, WM_EXITSIZEMOVE, WM_MOVING,
                WM_NCDESTROY, WM_WINDOWPOSCHANGING,
            },
        },
    };
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(hwnd, Some(moving), id);
    }
    // Windows may change the proposed rectangle again before committing it.
    // Only constrain position updates inside the widget's native move loop.
    thread_local! {
        static DRAGGING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if msg == WM_MOVING {
        DRAGGING.set(true);
    } else if msg == WM_EXITSIZEMOVE || msg == WM_NCDESTROY {
        DRAGGING.set(false);
    }
    let commit = msg == WM_WINDOWPOSCHANGING && DRAGGING.get();
    if (!commit && msg != WM_MOVING)
        || payload == 0
        || lp == 0
        || GetAsyncKeyState(VK_SHIFT as i32) < 0
    {
        return DefSubclassProc(hwnd, msg, wp, lp);
    }
    let mut cursor = POINT::default();
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetCursorPos(&mut cursor) == 0
        || GetMonitorInfoW(
            MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST),
            &mut info,
        ) == 0
    {
        return DefSubclassProc(hwnd, msg, wp, lp);
    }
    let dpi = GetDpiForWindow(hwnd).max(96);
    let px = |dip: u32| ((dip * dpi + 48) / 96) as i32;
    let gap = px((payload - 1) as u32);
    let work = info.rcWork;
    // WM_MOVING owns a writable proposed outer rectangle. Adjust it in place
    // within this message; calling set_position here would re-enter the move.
    let align = |pos: i32, len: i32, lo: i32, hi: i32| {
        let room = (hi - lo - len).max(0);
        let inset = gap.min(room / 2);
        let left = pos - lo;
        let right = room - left;
        if left.min(right) > inset + px(16) {
            pos
        } else if left <= right {
            lo + inset
        } else {
            lo + room - inset
        }
    };
    if commit {
        let pos = &mut *(lp as *mut WINDOWPOS);
        let mut bounds = RECT::default();
        if pos.flags & SWP_NOMOVE == 0
            && pos.flags & SWP_NOSIZE != 0
            && windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut bounds) != 0
        {
            pos.x = align(pos.x, bounds.right - bounds.left, work.left, work.right);
            pos.y = align(pos.y, bounds.bottom - bounds.top, work.top, work.bottom);
        }
        return DefSubclassProc(hwnd, msg, wp, lp);
    }
    let r = &mut *(lp as *mut RECT);
    let width = r.right - r.left;
    let height = r.bottom - r.top;
    r.left = align(r.left, width, work.left, work.right);
    r.top = align(r.top, height, work.top, work.bottom);
    r.right = r.left + width;
    r.bottom = r.top + height;
    1
}

pub fn compact_origin(
    w: &WebviewWindow,
    p: &super::settings::Placement,
    size: (f64, f64),
    gap: u8,
) -> (i32, i32) {
    let Some(m) = w.available_monitors().ok().and_then(|monitors| {
        monitors.into_iter().find(|m| {
            let a = m.work_area();
            p.x >= a.position.x
                && p.y >= a.position.y
                && p.x - a.position.x < a.size.width as i32
                && p.y - a.position.y < a.size.height as i32
        })
    }) else {
        return (p.x, p.y);
    };
    let a = m.work_area();
    let px = |v: f64| (v * m.scale_factor()).round() as i32;
    let gap = px(gap as f64);
    (
        axis(
            p.x,
            px(p.width),
            px(size.0),
            a.position.x,
            a.size.width as i32,
            gap,
            gap,
            px(2.),
        ),
        axis(
            p.y,
            px(p.height),
            px(size.1),
            a.position.y,
            a.size.height as i32,
            gap,
            gap,
            px(2.),
        ),
    )
}
