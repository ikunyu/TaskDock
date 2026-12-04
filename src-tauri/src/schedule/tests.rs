use super::*;
use crate::{
    db::Database,
    tasks::{TaskDraft, TaskStatus},
};
use chrono::{Datelike, Duration, Local};

fn database() -> (tempfile::TempDir, Database) {
    let directory = tempfile::tempdir().unwrap();
    let database = Database::open(&directory.path().join("recurrence.sqlite3")).unwrap();
    (directory, database)
}

/// A weekly series must roll over on its cycle day even when the previous
/// occurrence was completed: one live instance per cycle, history preserved.
#[test]
fn weekly_series_regenerates_after_the_previous_occurrence_is_completed() {
    let (_directory, database) = database();
    let today = Local::now().date_naive();
    let start = today - Duration::days(7);
    let mut draft = TaskDraft {
        title: "weekly".into(),
        planned_date: Some(today.to_string()),
        ..Default::default()
    };
    draft.schedule = Some(ScheduleConfig {
        recurrence: Some(Recurrence {
            frequency: Frequency::Weekly,
            interval: 1,
            weekdays: vec![today.weekday().num_days_from_monday()],
            month_day: None,
            until: None,
        }),
        ..Default::default()
    });
    let created = database.create_task(draft).unwrap();
    let id = created.task_id.clone().unwrap();
    // Move the series one cycle back so today is its next cycle day.
    {
        let c = database.connection.lock().unwrap();
        c.execute(
            "UPDATE recurrence_series SET start_date=?1,cursor_date=?1",
            [start.to_string()],
        )
        .unwrap();
        c.execute(
            "UPDATE task_schedule SET occurrence_date=?1",
            [start.to_string()],
        )
        .unwrap();
        c.execute(
            "UPDATE tasks SET planned_date=?1",
            [start.to_string()],
        )
        .unwrap();
    }
    let version = database
        .task_snapshot()
        .unwrap()
        .tasks
        .into_iter()
        .find(|t| t.id == id)
        .unwrap()
        .version;
    database
        .set_task_status(&id, version, TaskStatus::Completed, false)
        .unwrap();
    database.schedule_tick().unwrap();
    let tasks = database.task_snapshot().unwrap().tasks;
    let series_pending: Vec<_> = tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Pending && t.deleted_at.is_none())
        .filter(|t| {
            t.schedule
                .as_ref()
                .is_some_and(|s| s.series_id.is_some())
        })
        .collect();
    assert_eq!(
        series_pending.len(),
        1,
        "expected one fresh occurrence for the next cycle, got {}",
        series_pending.len()
    );
    assert_eq!(
        series_pending[0].planned_date.as_deref(),
        Some(today.to_string().as_str())
    );
    assert!(tasks.iter().any(|t| t.id == id && t.status == TaskStatus::Completed));
}
