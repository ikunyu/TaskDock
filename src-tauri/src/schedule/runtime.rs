use crate::{desktop::DesktopRuntime, service::LocalService};
use std::{
    sync::{atomic::Ordering, Arc},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

pub fn start(app: AppHandle) {
    // Registered once during setup, never per WebView or per scheduling tick.
    let click_app = app.clone();
    if let Err(e) = app.notification().on_action(move |action| {
        if action.action_id() != "tap" {
            return;
        }
        let json = serde_json::to_value(action).unwrap_or_default();
        let id = json
            .pointer("/notification/extra/taskId")
            .and_then(|v| v.as_str())
            .filter(|id| uuid::Uuid::parse_str(id).is_ok())
            .map(str::to_owned);
        let app = click_app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let editor_visible = app
                .get_webview_window("editor")
                .and_then(|window| window.is_visible().ok())
                .unwrap_or(false);
            // Do not replace the current editor draft when a toast is clicked.
            let result = if let Some(id) = id.filter(|_| !editor_visible) {
                crate::commands::present_editor(
                    &app,
                    crate::commands::EditorTarget {
                        task_id: Some(id),
                        ..Default::default()
                    },
                )
            } else {
                crate::commands::present_settings(&app, Some("reminders"))
            };
            if let Err(error) = result {
                log::warn!("could not open reminder: {}", error.code);
            }
        });
    }) {
        log::warn!("notification click handler unavailable: {e}");
    }
    std::thread::spawn(move || {
        let service = app.state::<Arc<LocalService>>().inner().clone();
        let mut last_send = Instant::now()
            .checked_sub(Duration::from_secs(60))
            .unwrap_or_else(Instant::now);
        while !app
            .state::<DesktopRuntime>()
            .quitting
            .load(Ordering::SeqCst)
        {
            // One merged toast per 30 seconds, bounded catch-up after sleep/restart.
            if last_send.elapsed() >= Duration::from_secs(30) {
                let epoch = service.epoch.load(Ordering::SeqCst);
                let result = service.with_database(|db| db.schedule_tick());
                match result {
                    Ok(Some((result, batch))) => {
                        if epoch != service.epoch.load(Ordering::SeqCst) {
                            continue;
                        }
                        crate::task_commands::publish(&app, result);
                        if app
                            .state::<DesktopRuntime>()
                            .quitting
                            .load(Ordering::SeqCst)
                        {
                            break;
                        }
                        let mode = service
                            .settings()
                            .map(|p| p.desktop.alert_mode)
                            .unwrap_or(0);
                        let mut overlay = Vec::new();
                        let delivery = service.with_database(|db| {
                            if epoch != service.epoch.load(Ordering::SeqCst) { return Ok(()); }
                            db.dispatch_reminders(&batch, |batch| {
                            if !batch.is_empty() {
                            if mode != 0 {
                                overlay=batch.clone();
                                if mode == 1 {
                                    last_send=Instant::now();
                                    return;
                                }
                            }
                            let title = if batch.len() == 1 {
                                batch[0].title.chars().take(120).collect::<String>()
                            } else {
                                format!("TaskDock · {} 条到期提醒", batch.len())
                            };
                            let body = if batch.len() == 1 {
                                format!(
                                    "任务提醒 · {}\n可在 TaskDock 提醒中心稍后提醒。",
                                    super::calendar::instant(&batch[0].scheduled_at)
                                        .map(|at| at.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
                                        .unwrap_or_else(|_| "已到提醒时间".to_string())
                                )
                            } else {
                                format!(
                                    "{}\n打开 TaskDock 提醒中心查看全部。",
                                    batch
                                        .iter()
                                        .take(3)
                                        .map(|r| r.title.chars().take(60).collect::<String>())
                                        .collect::<Vec<_>>()
                                        .join("、")
                                )
                            };
                            // Persisted inbox is ALWAYS available: desktop permission_state
                            // reports Granted even when Windows suppresses notifications.
                            let send = app
                                .notification()
                                .builder()
                                .title(title)
                                .body(body)
                                .extra(
                                    "taskId",
                                    if batch.len() == 1 {
                                        Some(batch[0].task_id.clone())
                                    } else {
                                        None
                                    },
                                )
                                .show();
                            if let Err(e) = send {
                                log::warn!("notification preparation failed; persistent inbox retained: {e}");
                            }
                            last_send = Instant::now();
                        }
                        })
                        });
                        if let Err(e) = delivery {
                            log::warn!("notification dispatch deferred; inbox retained: {e}");
                        }
                        if !overlay.is_empty() {
                            crate::desktop::capsule::enqueue(&app, epoch, overlay);
                        }
                    }
                    Ok(None) => {}
                    Err(e) => log::warn!("scheduler tick deferred: {e}"),
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}
