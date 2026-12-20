use crate::{error::AppError, service::LocalService, tasks::MutationResult};
use std::sync::Arc;
use tauri::{AppHandle, State, WebviewWindow};

#[tauri::command]
pub async fn reminder_action(
    app: AppHandle,
    window: WebviewWindow,
    database: State<'_, Arc<LocalService>>,
    id: String,
    minutes: Option<i64>,
) -> Result<MutationResult, AppError> {
    if !matches!(window.label(), "editor" | "settings") {
        return Err(AppError::forbidden());
    }
    let result =
        crate::task_commands::run(database.inner(), move |db| db.reminder_action(&id, minutes))
            .await?;
    Ok(crate::task_commands::publish(&app, result))
}
