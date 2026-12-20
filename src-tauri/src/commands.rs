use crate::{
    db::{SettingsSnapshot, Theme, SCHEMA_VERSION},
    error::AppError,
    service::LocalService,
};
use serde::Serialize;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

pub const SETTINGS_EVENT: &str = "taskdock://settings-changed";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapSnapshot {
    theme: Theme,
    desktop: crate::desktop::settings::DesktopSettings,
    revision: i64,
    app_version: &'static str,
    schema_version: u32,
}

#[tauri::command]
pub async fn bootstrap(
    database: State<'_, Arc<LocalService>>,
) -> Result<BootstrapSnapshot, AppError> {
    let database = Arc::clone(database.inner());
    let settings = tauri::async_runtime::spawn_blocking(move || database.settings())
        .await
        .map_err(AppError::internal)?
        .map_err(AppError::service)?;
    Ok(BootstrapSnapshot {
        theme: settings.theme,
        desktop: settings.desktop,
        revision: settings.revision,
        app_version: env!("CARGO_PKG_VERSION"),
        schema_version: SCHEMA_VERSION,
    })
}

#[tauri::command]
pub async fn set_theme(
    app: AppHandle,
    window: WebviewWindow,
    database: State<'_, Arc<LocalService>>,
    theme: Theme,
) -> Result<SettingsSnapshot, AppError> {
    if window.label() != "settings" {
        return Err(AppError::forbidden());
    }
    let database = Arc::clone(database.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = app.state::<crate::desktop::DesktopRuntime>();
        let _gate = runtime.gate.lock().map_err(AppError::internal)?;
        let settings = database.set_theme(theme).map_err(AppError::internal)?;
        crate::desktop::theme::apply(&app, settings.theme);
        if let Err(error) = app.emit(SETTINGS_EVENT, &settings) {
            // The transaction has committed. A missed event is repaired by bootstrap on focus.
            log::warn!("settings committed but event delivery failed: {error}");
        }
        Ok(settings)
    })
    .await
    .map_err(AppError::internal)?
}

fn can_show(caller: &str, target: &str) -> bool {
    matches!(
        (caller, target),
        ("widget", "quick-entry" | "editor" | "food" | "settings")
            | ("editor", "settings" | "food")
            | ("food", "settings")
            | ("settings", "editor")
    )
}

/// What the editor window should show when it is presented.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorTarget {
    pub task_id: Option<String>,
    pub planned_date: Option<String>,
    pub wishlist: bool,
}

#[derive(Default)]
pub struct OpenEditor(pub std::sync::Mutex<Option<EditorTarget>>);

#[tauri::command]
pub async fn open_task_editor(
    app: AppHandle,
    window: WebviewWindow,
    task_id: Option<String>,
    planned_date: Option<String>,
    wishlist: Option<bool>,
) -> Result<(), AppError> {
    if !can_show(window.label(), "editor") {
        return Err(AppError::forbidden());
    }
    let target = EditorTarget {
        task_id,
        planned_date,
        wishlist: wishlist.unwrap_or(false),
    };
    tauri::async_runtime::spawn_blocking(move || present_editor(&app, target))
        .await
        .map_err(AppError::internal)?
}

pub(crate) fn present_editor(app: &AppHandle, target: EditorTarget) -> Result<(), AppError> {
    {
        let state = app.state::<OpenEditor>();
        *state.0.lock().map_err(|_| AppError::internal("editor state"))? = Some(target);
    }
    crate::desktop::present_tool(app, "editor")?;
    app.emit_to("editor", "taskdock://editor-open", ())
        .map_err(AppError::internal)
}

#[tauri::command]
pub fn take_editor_target(
    app: AppHandle,
    window: WebviewWindow,
) -> Result<Option<EditorTarget>, AppError> {
    if window.label() != "editor" {
        return Err(AppError::forbidden());
    }
    let state = app.state::<OpenEditor>();
    let value = state
        .0
        .lock()
        .map_err(|_| AppError::internal("editor state"))?
        .take();
    Ok(value)
}

#[tauri::command]
pub async fn open_settings_window(
    app: AppHandle,
    window: WebviewWindow,
    section: Option<String>,
) -> Result<(), AppError> {
    if !can_show(window.label(), "settings")
        || section.as_deref().is_some_and(|s| !matches!(s, "status" | "reminders"))
    {
        return Err(AppError::forbidden());
    }
    tauri::async_runtime::spawn_blocking(move || present_settings(&app, section.as_deref()))
        .await
        .map_err(AppError::internal)?
}

pub(crate) fn present_settings(app: &AppHandle, section: Option<&str>) -> Result<(), AppError> {
    crate::desktop::present_tool(app, "settings")?;
    if let Some(section) = section {
        app.emit_to("settings", "taskdock://open-settings", section)
            .map_err(AppError::internal)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn open_food_window(app: AppHandle, window: WebviewWindow) -> Result<(), AppError> {
    if !can_show(window.label(), "food") {
        return Err(AppError::forbidden());
    }
    tauri::async_runtime::spawn_blocking(move || crate::desktop::present_tool(&app, "food"))
        .await
        .map_err(AppError::internal)?
}

#[tauri::command]
pub async fn show_window(
    app: AppHandle,
    window: WebviewWindow,
    label: String,
) -> Result<(), AppError> {
    if !can_show(window.label(), &label) {
        return Err(AppError::forbidden());
    }
    tauri::async_runtime::spawn_blocking(move || {
        if label == "widget" {
            crate::desktop::show_widget(&app)
        } else {
            crate::desktop::present(&app, &label)
        }
    })
    .await
    .map_err(AppError::internal)?
}
#[tauri::command]
pub async fn hide_current_window(app: AppHandle, window: WebviewWindow) -> Result<(), AppError> {
    match window.label() {
        "widget" => tauri::async_runtime::spawn_blocking(move || crate::desktop::close_workspace(&app))
            .await
            .map_err(AppError::internal)?,
        "quick-entry" | "editor" | "food" | "settings" => window.hide().map_err(AppError::internal),
        _ => Err(AppError::forbidden()),
    }
}
#[tauri::command]
pub fn report_frontend_error(code: String) -> Result<(), AppError> {
    if !matches!(
        code.as_str(),
        "VUE_ERROR" | "UNHANDLED_REJECTION" | "WINDOW_ERROR" | "SERVICE_ERROR"
    ) {
        return Err(AppError::forbidden());
    }
    log::warn!("frontend: {code}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_targets_are_restricted() {
        assert!(can_show("settings", "editor"));
        assert!(can_show("widget", "quick-entry"));
        for (caller, target) in [
            ("quick-entry", "main"),
            ("widget", "main"),
            ("widget", "widget"),
            ("main", "remote"),
            ("unknown", "widget"),
        ] {
            assert!(!can_show(caller, target));
        }
    }
}
