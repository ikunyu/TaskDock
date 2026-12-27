use super::{
    backup,
    commands::{authorize, run},
};
use crate::{
    error::{AppError, ServiceError},
    schedule::{repository::retire_occurrence, Recurrence},
    service::LocalService,
    tasks::{repository::snapshot, MutationResult, TaskDraft, TaskSnapshot, TaskStatus},
};
use chrono::Local;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{atomic::Ordering, Arc},
};
use tauri::{AppHandle, Emitter, State, WebviewWindow};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    snapshot: TaskSnapshot,
    groups: Vec<Vec<Source>>,
    epoch: u64,
    today: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Source {
    key: String,
    title: String,
    start: String,
    rule: Option<Recurrence>,
    active: bool,
    pending: Vec<String>,
    // The only instance that may survive cleanup of this source.
    current: Option<String>,
    template: Option<TaskDraft>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Request {
    revision: i64,
    epoch: u64,
    today: String,
    keep: String,
    remove: Vec<String>,
    tidy: bool,
    expected_tasks: Vec<String>,
    expected_rules: Vec<String>,
    confirmed: bool,
}

fn name(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn inspect(c: &Connection, epoch: u64) -> Result<Inspection, ServiceError> {
    let snapshot = snapshot(c)?;
    let today = Local::now().date_naive().to_string();
    let mut sources = BTreeMap::new();
    let mut q = c.prepare(
        "SELECT id,start_date,rule_json,template_json,active,end_date FROM recurrence_series",
    )?;
    let mut rows = q.query([])?;
    while let Some(row) = rows.next()? {
        let sid: String = row.get(0)?;
        let key = format!("s:{sid}");
        let template: TaskDraft = serde_json::from_str(&row.get::<_, String>(3)?)?;
        let mut rule: Recurrence = serde_json::from_str(&row.get::<_, String>(2)?)?;
        rule.until = row.get(5)?;
        sources.insert(
            key.clone(),
            Source {
                key,
                title: template.title.clone(),
                start: row.get(1)?,
                rule: Some(rule),
                active: row.get(4)?,
                pending: vec![],
                current: None,
                template: Some(template),
            },
        );
    }
    let mut newest = BTreeMap::<String, (String, Option<String>)>::new();
    for t in &snapshot.tasks {
        if t.deleted_at.is_some() {
            continue;
        }
        let pending = t.status == TaskStatus::Pending;
        let schedule = t.schedule.as_ref();
        if let Some(sid) = schedule.and_then(|s| s.series_id.as_ref()) {
            let key = format!("s:{sid}");
            let Some(source) = sources.get_mut(&key) else {
                continue;
            };
            if pending {
                source.pending.push(t.id.clone());
            }
            if let Some(day) = schedule.and_then(|s| s.occurrence_date.as_ref()) {
                if pending && source.start > today && day == &source.start {
                    source.current = Some(t.id.clone());
                }
                if day <= &today && newest.get(&key).is_none_or(|(old, _)| old < day) {
                    newest.insert(key, (day.clone(), pending.then(|| t.id.clone())));
                }
            }
        } else if pending {
            // Undated wishes do not belong to a dated recurrence.
            let Some(start) = t.planned_date.clone() else {
                continue;
            };
            let key = format!("t:{}", t.id);
            sources.insert(
                key.clone(),
                Source {
                    key,
                    title: t.title.clone(),
                    start,
                    rule: schedule.and_then(|s| s.config.recurrence.clone()),
                    active: false,
                    pending: vec![t.id.clone()],
                    current: Some(t.id.clone()),
                    template: None,
                },
            );
        }
    }
    let mut names = BTreeMap::<String, Vec<Source>>::new();
    for (key, mut s) in sources {
        if s.pending.is_empty() && !s.active {
            continue;
        }
        if s.template.is_some() && s.start <= today {
            s.current = newest.remove(&key).and_then(|(_, id)| id);
        }
        names.entry(name(&s.title)).or_default().push(s);
    }
    let groups = names
        .into_values()
        .filter(|g| {
            g.len() > 1
                || g.iter()
                    .any(|s| s.pending.len() > usize::from(s.current.is_some()))
        })
        .collect();
    Ok(Inspection {
        snapshot,
        groups,
        epoch,
        today,
    })
}

struct Plan {
    tasks: BTreeSet<String>,
    rules: BTreeSet<String>,
    future: BTreeSet<String>,
}
fn plan(view: &Inspection, r: &Request, revision: i64) -> Result<Plan, ServiceError> {
    if !r.confirmed || (r.remove.is_empty() && !r.tidy) {
        return Err(ServiceError::Validation("请先选择要修复的记录并确认。"));
    }
    if view.snapshot.revision != revision || view.today != r.today || view.epoch != r.epoch {
        return Err(ServiceError::Conflict);
    }
    let group = view
        .groups
        .iter()
        .find(|g| g.iter().any(|s| s.key == r.keep))
        .ok_or(ServiceError::Conflict)?;
    let keeper = group
        .iter()
        .find(|s| s.key == r.keep)
        .ok_or(ServiceError::Conflict)?;
    let mut plan = Plan {
        tasks: BTreeSet::new(),
        rules: BTreeSet::new(),
        future: BTreeSet::new(),
    };
    for key in &r.remove {
        if key == &r.keep {
            return Err(ServiceError::Conflict);
        }
        let source = group
            .iter()
            .find(|s| &s.key == key)
            .ok_or(ServiceError::Conflict)?;
        if source.active {
            if !keeper.active {
                return Err(ServiceError::Validation(
                    "请选择保留一条仍在生效的重复规则。",
                ));
            }
            plan.rules.insert(key.clone());
        }
        plan.tasks.extend(source.pending.iter().cloned());
    }
    if r.tidy {
        if !keeper.active && keeper.current.is_none() {
            return Err(ServiceError::Conflict);
        }
        for id in &keeper.pending {
            if Some(id) != keeper.current.as_ref() {
                plan.tasks.insert(id.clone());
            }
        }
    }
    if (plan.tasks.is_empty() && plan.rules.is_empty())
        || plan.tasks != r.expected_tasks.iter().cloned().collect()
        || plan.rules != r.expected_rules.iter().cloned().collect()
    {
        return Err(ServiceError::Conflict);
    }
    for t in &view.snapshot.tasks {
        if !plan.tasks.contains(&t.id) {
            continue;
        }
        if t.deleted_at.is_some()
            || t.status != TaskStatus::Pending
            || name(&t.title) != name(&keeper.title)
        {
            return Err(ServiceError::Validation(
                "系列中有单独改名的任务，请手动核对。",
            ));
        }
        if t.schedule
            .as_ref()
            .and_then(|s| s.series_id.as_ref())
            .is_some_and(|id| r.keep.strip_prefix("s:") == Some(id.as_str()))
            && t.schedule
                .as_ref()
                .and_then(|s| s.occurrence_date.as_ref())
                .is_some_and(|d| d > &view.today)
        {
            plan.future.insert(t.id.clone());
        }
    }
    Ok(plan)
}

fn repair(s: &LocalService, r: Request) -> Result<(MutationResult, String), ServiceError> {
    let _gate = s.data_gate.lock().map_err(|_| ServiceError::Lock)?;
    s.with_database(|db|{
        let epoch=s.epoch.load(Ordering::SeqCst);
        {
            let c=db.connection.lock().map_err(|_|ServiceError::Lock)?;
            plan(&inspect(&c,epoch)?,&r,r.revision)?;
        }
        let dir=backup::directory(&s.path)?;
        let entry=backup::create(db,&s.path,&dir,"safety")?;
        backup::select(&dir,&entry.id)?;
        let result=db.mutate_tasks(|tx,_|{
            // mutate_tasks has already advanced the revision inside this transaction.
            let view=inspect(tx,epoch)?;
            let plan=plan(&view,&r,r.revision.checked_add(1).ok_or(ServiceError::Conflict)?)?;
            for key in &plan.rules {
                let id=key.strip_prefix("s:").ok_or(ServiceError::Conflict)?;
                if tx.execute("UPDATE recurrence_series SET active=0,version=version+1 WHERE id=?1 AND active=1",[id])?!=1 {return Err(ServiceError::Conflict)}
            }
            for id in &plan.tasks {
                retire_occurrence(tx,id,plan.future.contains(id))?;
            }
            if !plan.future.is_empty(){
                let id=r.keep.strip_prefix("s:").ok_or(ServiceError::Conflict)?;
                tx.execute("UPDATE recurrence_series SET cursor_date=MAX(start_date,MIN(cursor_date,?1)) WHERE id=?2",rusqlite::params![r.today,id])?;
            }
            Ok((None,None))
        })?;
        Ok((result,entry.filename))
    })
}

#[tauri::command]
pub async fn inspect_recurrences(
    window: WebviewWindow,
    service: State<'_, Arc<LocalService>>,
) -> Result<Inspection, AppError> {
    authorize(&window)?;
    run(service.inner(), |s| {
        s.with_database(|db| {
            let c = db.connection.lock().map_err(|_| ServiceError::Lock)?;
            inspect(&c, s.epoch.load(Ordering::SeqCst))
        })
    })
    .await
}

#[tauri::command]
pub async fn repair_recurrences(
    app: AppHandle,
    window: WebviewWindow,
    service: State<'_, Arc<LocalService>>,
    request: Request,
) -> Result<String, AppError> {
    authorize(&window)?;
    let result = run(service.inner(), move |s| repair(s, request)).await;
    let _ = app.emit("taskdock://data-changed", ());
    let (mutation, filename) = result?;
    crate::task_commands::publish(&app, mutation);
    Ok(filename)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedule::{Frequency, ScheduleConfig};
    fn view(s: &LocalService) -> Inspection {
        let db = s.database().unwrap();
        let c = db.connection.lock().unwrap();
        inspect(&c, s.epoch.load(Ordering::SeqCst)).unwrap()
    }
    fn fixture() -> (tempfile::TempDir, LocalService, Request) {
        let dir = tempfile::tempdir().unwrap();
        let s = LocalService::new(dir.path().join("data/taskdock.sqlite3"));
        let db = s.database().unwrap();
        for i in 0..4 {
            let id = db
                .create_task(TaskDraft {
                    title: "fixture".into(),
                    planned_date: Some(
                        (Local::now().date_naive()
                            + chrono::Duration::days(if i == 1 { 1 } else { 0 }))
                        .to_string(),
                    ),
                    schedule: (i != 3).then_some(ScheduleConfig {
                        recurrence: Some(Recurrence {
                            frequency: Frequency::Daily,
                            interval: 1,
                            weekdays: vec![],
                            month_day: None,
                            until: None,
                        }),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .unwrap()
                .task_id
                .unwrap();
            if i == 2 {
                db.set_task_status(&id, 1, TaskStatus::Completed, false)
                    .unwrap();
            }
        }
        let v = view(&s);
        let group = &v.groups[0];
        assert_eq!(group.len(), 4);
        let keep = group
            .iter()
            .find(|a| a.active && a.current.is_some() && a.start == v.today)
            .unwrap();
        let remove: Vec<_> = group
            .iter()
            .filter(|a| a.active && a.key != keep.key)
            .map(|a| a.key.clone())
            .collect();
        let expected_tasks = group
            .iter()
            .find(|a| a.start > v.today)
            .unwrap()
            .pending
            .clone();
        assert_eq!(expected_tasks.len(), 1);
        (
            dir,
            s,
            Request {
                revision: v.snapshot.revision,
                epoch: v.epoch,
                today: v.today,
                keep: keep.key.clone(),
                expected_rules: remove.clone(),
                remove,
                expected_tasks,
                tidy: false,
                confirmed: true,
            },
        )
    }
    #[test]
    fn next_cycle_and_future_cleanup() {
        let (_dir, s, mut r) = fixture();
        let db = s.database().unwrap();
        let sid = r.keep[2..].to_string();
        let future = r.expected_tasks[0].clone();
        db.connection
            .lock()
            .unwrap()
            .execute(
                "UPDATE task_schedule SET series_id=?1 WHERE task_id=?2",
                [&sid, &future],
            )
            .unwrap();
        r.tidy = true;
        repair(&s, r).unwrap();
        let yesterday = (Local::now().date_naive() - chrono::Duration::days(1)).to_string();
        {
            let c = db.connection.lock().unwrap();
            c.execute(
                "UPDATE recurrence_series SET start_date=?1,cursor_date=?1 WHERE id=?2",
                [&yesterday, &sid],
            )
            .unwrap();
            c.execute(
                "UPDATE task_schedule SET occurrence_date=?1 WHERE series_id=?2",
                [&yesterday, &sid],
            )
            .unwrap();
        }
        db.schedule_tick().unwrap();
        db.schedule_tick().unwrap();
        let v = view(&s);
        let active: Vec<_> = v.groups[0].iter().filter(|a| a.active).collect();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].pending.len(), 1);
        assert_eq!(
            v.snapshot
                .tasks
                .iter()
                .find(|t| Some(&t.id) == active[0].current.as_ref())
                .unwrap()
                .planned_date
                .as_ref(),
            Some(&v.today)
        );
    }
    #[test]
    fn blocked_backup_and_changed_selection() {
        let (_dir, s, mut r) = fixture();
        r.expected_tasks.clear();
        assert!(repair(&s, r).is_err());
        let (_dir, s, r) = fixture();
        let rev = r.revision;
        std::fs::write(backup::directory(&s.path).unwrap(), b"blocked").unwrap();
        assert!(repair(&s, r).is_err());
        assert_eq!(view(&s).snapshot.revision, rev);
    }
    #[test]
    fn repair_and_restore() {
        let (_dir, s, r) = fixture();
        let (_, file) = repair(&s, r).unwrap();
        let v = view(&s);
        assert_eq!(v.groups[0].len(), 2);
        assert_eq!(
            v.snapshot
                .tasks
                .iter()
                .filter(|t| t.deleted_at.is_none())
                .count(),
            3
        );
        let entries = backup::list(&backup::directory(&s.path).unwrap()).unwrap();
        let entry = entries.iter().find(|a| a.filename == file).unwrap();
        s.restore_backup(&entry.id, true).unwrap();
        assert_eq!(view(&s).groups[0].len(), 4);
    }
    #[test]
    fn rollback_and_stale_preview() {
        let (_dir, s, mut r) = fixture();
        r.revision -= 1;
        assert!(repair(&s, r).is_err());
        let (_dir, s, r) = fixture();
        s.database().unwrap().connection.lock().unwrap().execute_batch("CREATE TRIGGER fail BEFORE UPDATE OF deleted_at ON tasks BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
        let rev = r.revision;
        assert!(repair(&s, r).is_err());
        let v = view(&s);
        assert_eq!(v.snapshot.revision, rev);
        assert_eq!(v.groups[0].iter().filter(|a| a.active).count(), 3);
    }
}
