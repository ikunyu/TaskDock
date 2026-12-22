//! Only the latest active delivery may be controlled by this small local WebView.
use crate::{error::AppError, schedule::Reminder, service::LocalService};
use std::{
    path::PathBuf,
    sync::{atomic::Ordering, mpsc, Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

#[derive(Clone)]
struct Notice {
    key: String,
    epoch: u64,
    rows: Vec<Reminder>,
    expires: Option<Instant>,
}
struct Queue(Mutex<Option<Notice>>, mpsc::SyncSender<()>);

pub fn initialize(app: &AppHandle, directory: PathBuf) {
    let (wake, events) = mpsc::sync_channel(1);
    app.manage(Queue(Mutex::new(None), wake));
    let app = app.clone();
    std::thread::spawn(move || {
        while !app
            .state::<super::DesktopRuntime>()
            .quitting
            .load(Ordering::SeqCst)
        {
            let Some(notice) = app.state::<Queue>().0.lock().ok().and_then(|v| v.clone()) else {
                if events.recv().is_err() {
                    break;
                }
                continue;
            };
            if events.recv_timeout(Duration::from_millis(500)).is_ok() {
                continue;
            }

            if let Err(e) = refresh(&app, &directory, &notice) {
                log::warn!("capsule unavailable; reminder retained in center: {e}");
                clear(&app, &notice.key);
            }
        }
    });
}

pub fn enqueue(app: &AppHandle, epoch: u64, rows: Vec<Reminder>) {
    if let Ok(mut q) = app.state::<Queue>().0.lock() {
        let mut rows = rows;
        if let Some(previous) = q.take().filter(|p| p.epoch == epoch && p.expires.is_none()) {
            for r in previous.rows {
                if rows.len() >= 100 {
                    break;
                }
                if !rows.iter().any(|item| item.id == r.id) {
                    rows.push(r)
                }
            }
        }
        *q = Some(Notice {
            key: uuid::Uuid::new_v4().to_string(),
            epoch,
            rows,
            expires: None,
        });
    }
    if let Some(w) = app.get_webview_window("capsule") {
        let _ = w.hide();
    }
    let _ = app.state::<Queue>().1.try_send(());
}
fn clear(app: &AppHandle, key: &str) {
    if let Ok(mut q) = app.state::<Queue>().0.lock() {
        if q.as_ref().is_some_and(|n| n.key == key) {
            *q = None;
            drop(q);
            if let Some(w) = app.get_webview_window("capsule") {
                let _ = w.hide();
            }
        }
    }
}

fn refresh(app: &AppHandle, directory: &std::path::Path, n: &Notice) -> tauri::Result<()> {
    let service = app.state::<Arc<LocalService>>();
    if service.epoch.load(Ordering::SeqCst) != n.epoch
        || n.expires.is_some_and(|at| Instant::now() >= at)
    {
        clear(app, &n.key);
        return Ok(());
    }
    let Some(owner) = app.get_webview_window("widget") else {
        return Ok(());
    };
    if super::native::fullscreen_foreground(&owner) != Some(false) {
        if n.expires.is_some() {
            clear(app, &n.key)
        }
        return Ok(());
    }
    if n.expires.is_some() {
        // Stop showing a notice dismissed or completed in a different window.
        let mut count = 0;
        if service
            .with_database(|db| db.dispatch_reminders(&n.rows, |rows| count = rows.len()))
            .is_ok()
            && count != n.rows.len()
        {
            clear(app, &n.key);
        }
        return Ok(());
    }
    let Ok(settings) = service.settings() else {
        return Ok(());
    };
    if settings.desktop.alert_mode == 0 {
        clear(app, &n.key);
        return Ok(());
    }
    let Some(w) = app.get_webview_window("capsule") else {
        WebviewWindowBuilder::new(app, "capsule", WebviewUrl::App("capsule.html".into()))
            .data_directory(directory.to_owned())
            .title("TaskDock · 到期提醒")
            .inner_size(336., 46.)
            .visible(false)
            .focused(false)
            .focusable(false)
            .transparent(true)
            .shadow(false)
            .decorations(false)
            .resizable(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .build()?;
        return Ok(());
    };
    let mut active = Vec::new();
    if service
        .with_database(|db| db.dispatch_reminders(&n.rows, |rows| active = rows))
        .is_err()
    {
        return Ok(());
    }
    let Some(first) = active.first() else {
        clear(app, &n.key);
        return Ok(());
    };
    let title = if active.len() == 1 {
        first.title.clone()
    } else {
        format!("{} 条到期提醒 · {}", active.len(), first.title)
    };
    let single = active.len() == 1;
    if let Ok(mut q) = app.state::<Queue>().0.lock() {
        if let Some(item) = q.as_mut().filter(|v| v.key == n.key) {
            item.rows = active;
        } else {
            return Ok(());
        }
    }
    // Repeat until the page has installed its listener and acknowledged this key.
    w.emit_to(
        "capsule",
        "capsule-notice",
        serde_json::json!({"key":n.key,"title":title,"single":single,"theme":settings.theme}),
    )?;
    Ok(())
}

#[tauri::command]
pub async fn capsule_action(
    app: AppHandle,
    window: WebviewWindow,
    key: String,
    action: String,
) -> Result<(), AppError> {
    if window.label() != "capsule" {
        return Err(AppError::forbidden());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let n = app
            .state::<Queue>()
            .0
            .lock()
            .map_err(AppError::internal)?
            .clone()
            .filter(|v| v.key == key)
            .ok_or_else(AppError::forbidden)?;
        let service = app.state::<Arc<LocalService>>();
        if service.epoch.load(Ordering::SeqCst) != n.epoch {
            return Err(AppError::forbidden());
        }
        if action != "show" && n.expires.is_none_or(|until| Instant::now() >= until) {
            return Err(AppError::forbidden());
        }
        let owner = app
            .get_webview_window("widget")
            .ok_or_else(AppError::forbidden)?;
        match action.as_str() {
            "show" | "expand" | "fold" => {
                if super::native::fullscreen_foreground(&owner) != Some(false) {
                    return Ok(());
                }
                let Some(m) = owner.current_monitor().map_err(AppError::internal)? else {
                    return Ok(());
                };
                let area = m.work_area();
                let scale = m.scale_factor();
                let width = (336. * scale).round() as u32;
                let height = ((if action == "expand" { 94. } else { 46. }) * scale).round() as u32;
                window
                    .set_position(PhysicalPosition::new(
                        area.position.x + (area.size.width as i32 - width as i32) / 2,
                        area.position.y + (14. * scale) as i32,
                    ))
                    .map_err(AppError::internal)?;
                window
                    .set_size(tauri::PhysicalSize::new(width, height))
                    .map_err(AppError::internal)?;
                if action == "show" {
                    let seconds = service
                        .settings()
                        .map_err(AppError::service)?
                        .desktop
                        .alert_seconds;
                    let queue = app.state::<Queue>();
                    let mut q = queue.0.lock().map_err(AppError::internal)?;
                    let current = q
                        .as_mut()
                        .filter(|v| v.key == key)
                        .ok_or_else(AppError::forbidden)?;
                    if current.expires.is_some() {
                        return Ok(());
                    }
                    current.expires = Some(Instant::now() + Duration::from_secs(seconds.into()));
                    drop(q);
                    if let Err(error) = super::native::show_widget(&window, true) {
                        clear(&app, &key);
                        return Err(AppError::internal(error));
                    }
                    if queue.0.lock().map_err(AppError::internal)?.is_none() {
                        window.hide().map_err(AppError::internal)?;
                    }
                }
                return Ok(());
            }
            "view" => crate::commands::present_settings(&app, Some("reminders"))?,
            "hide" => {}
            "later" | "dismiss" if n.rows.len() == 1 => {
                let result = service
                    .with_database(|db| {
                        if service.epoch.load(Ordering::SeqCst) != n.epoch {
                            return Err(crate::error::ServiceError::Conflict);
                        }
                        db.reminder_action(&n.rows[0].id, (action == "later").then_some(10))
                    })
                    .map_err(AppError::service)?;
                crate::task_commands::publish(&app, result);
            }
            _ => return Err(AppError::forbidden()),
        }
        clear(&app, &key);
        Ok(())
    })
    .await
    .map_err(AppError::internal)?
}
