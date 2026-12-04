use super::*;
use crate::{
    db::Database,
    tasks::{TaskDraft, TaskStatus},
};
use chrono::{Datelike, Duration, Local, NaiveDate};

fn database() -> (tempfile::TempDir, Database) {
    let directory = tempfile::tempdir().unwrap();
    let database = Database::open(&directory.path().join("recurrence.sqlite3")).unwrap();
    (directory, database)
}

/// Create a weekly series on today's weekday and move it `missed` days back, so
/// today is the next cycle day of an existing series.
fn weekly_series(database: &Database, missed: i64) -> (String, NaiveDate) {
    let today = Local::now().date_naive();
    let start = today - Duration::days(missed);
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
        c.execute("UPDATE tasks SET planned_date=?1", [start.to_string()])
            .unwrap();
    }
    (id, today)
}

fn complete(database: &Database, id: &str) {
    let version = database
        .task_snapshot()
        .unwrap()
        .tasks
        .into_iter()
        .find(|t| t.id == id)
        .unwrap()
        .version;
    database
        .set_task_status(id, version, TaskStatus::Completed, false)
        .unwrap();
}

/// A weekly series must roll over on its cycle day even when the previous
/// occurrence was completed: one live instance per cycle, history preserved.
#[test]
fn weekly_series_regenerates_after_the_previous_occurrence_is_completed() {
    let (_directory, database) = database();
    let (id, today) = weekly_series(&database, 7);
    complete(&database, &id);
    database.schedule_tick().unwrap();
    let tasks = database.task_snapshot().unwrap().tasks;
    let pending: Vec<_> = tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Pending && t.deleted_at.is_none())
        .collect();
    assert_eq!(pending.len(), 1, "one fresh occurrence for the next cycle");
    assert_eq!(
        pending[0].planned_date.as_deref(),
        Some(today.to_string().as_str())
    );
    assert!(tasks
        .iter()
        .any(|t| t.id == id && t.status == TaskStatus::Completed));
}

/// Missed cycles are skipped, not materialized and then soft-deleted: only the
/// current cycle survives, so a long absence cannot pile up tombstone rows.
#[test]
fn missed_cycles_are_skipped_instead_of_left_as_tombstones() {
    let (_directory, database) = database();
    let (_id, today) = weekly_series(&database, 21);
    database.schedule_tick().unwrap();
    let tasks = database.task_snapshot().unwrap().tasks;
    assert_eq!(
        tasks.len(),
        2,
        "expected the replaced occurrence plus the current cycle, got {}",
        tasks.len()
    );
    let live: Vec<_> = tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Pending && t.deleted_at.is_none())
        .collect();
    assert_eq!(live.len(), 1);
    assert_eq!(
        live[0].planned_date.as_deref(),
        Some(today.to_string().as_str())
    );
    assert_eq!(tasks.iter().filter(|t| t.deleted_at.is_some()).count(), 1);
}
