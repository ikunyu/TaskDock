use super::runtime::DesktopRuntime;
use crate::{error::AppError, service::LocalService};
use std::sync::Arc;
use tauri::{Manager, PhysicalPosition, WebviewWindow};

fn axis(pos: i32, old: i32, new: i32, start: i32, span: i32, gap: i32, tolerance: i32) -> i32 {
    let space = (span - new).max(0);
    let inset = gap.min(space / 2);
    let left = pos - start;
    let right = span - left - old;
    if left.abs() <= tolerance && left.abs() <= right.abs() {
        start + inset
    } else if right.abs() <= tolerance {
        start + space - inset
    } else {
        pos.clamp(start, start + space)
    }
}

pub fn target(
    w: &WebviewWindow,
    gap_dip: Option<u8>,
    size: Option<(f64, f64)>,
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
    let tolerance = if size.is_some() {
        gap + px(2.0)
    } else {
        px(12.0).max(gap)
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
            tolerance,
        ),
        axis(
            p.y,
            old.height as i32,
            height,
            a.position.y,
            a.size.height as i32,
            gap,
            tolerance,
        ),
    )))
}

#[cfg(windows)]
pub fn after_drag(w: WebviewWindow) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_SHIFT};
    std::thread::spawn(move || {
        // Only sample drag modifiers during a native move. Never install input hooks.
        let down = |key: u16| unsafe { GetAsyncKeyState(key as i32) < 0 };
        for _ in 0..1500 {
            std::thread::sleep(std::time::Duration::from_millis(40));
            if down(VK_LBUTTON) {
                continue;
            }
            if down(VK_SHIFT) {
                return;
            }
            if let Err(e) = finish(&w) {
                log::warn!("widget snap failed: {}", e.message)
            }
            return;
        }
    });
}
#[cfg(windows)]
fn finish(w: &WebviewWindow) -> Result<(), AppError> {
    let rt = w.state::<DesktopRuntime>();
    let _gate = rt.gate.lock().map_err(AppError::internal)?;
    let prefs = w
        .state::<Arc<LocalService>>()
        .settings()
        .map_err(AppError::service)?;
    if let Some((x, y)) = target(
        w,
        prefs.desktop.snap_edges.then_some(prefs.desktop.snap_gap),
        None,
    )
    .map_err(AppError::internal)?
    {
        w.set_position(PhysicalPosition::new(x, y))
            .map_err(AppError::internal)?;
    }
    Ok(())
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
            gap + px(2.),
        ),
        axis(
            p.y,
            px(p.height),
            px(size.1),
            a.position.y,
            a.size.height as i32,
            gap,
            gap + px(2.),
        ),
    )
}
