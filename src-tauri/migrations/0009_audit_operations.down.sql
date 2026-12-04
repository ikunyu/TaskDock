-- Developer-only: run in an explicit transaction and roll back on any failure.
-- Refuse to discard audit rows or backups that Schema 8 cannot represent.
CREATE TEMP TABLE taskdock_v9_rollback_guard(value INTEGER CHECK(value=0));
INSERT INTO taskdock_v9_rollback_guard
SELECT
    (SELECT COUNT(*) FROM task_history WHERE operation IN (
        'reminder_claim','reminder_snooze','reminder_dismiss',
        'recurrence_generate','recurrence_supersede'
    ))
    + (SELECT COUNT(*) FROM backup_records WHERE schema_version>8);
DROP TABLE taskdock_v9_rollback_guard;

CREATE TABLE task_history_v8 (
    id TEXT PRIMARY KEY NOT NULL,
    transaction_id TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    entity_type TEXT NOT NULL CHECK (entity_type IN ('task','category')),
    entity_id TEXT NOT NULL,
    task_id TEXT REFERENCES tasks(id) ON DELETE RESTRICT,
    operation TEXT NOT NULL CHECK (operation IN ('create','update','complete','reopen','delete','restore','category_create','category_update','category_delete','category_unlink')),
    before_json TEXT CHECK (before_json IS NULL OR json_valid(before_json)),
    after_json TEXT NOT NULL CHECK (json_valid(after_json)),
    occurred_at TEXT NOT NULL
) STRICT;
INSERT INTO task_history_v8 SELECT * FROM task_history;
DROP TABLE task_history;
ALTER TABLE task_history_v8 RENAME TO task_history;
CREATE INDEX idx_history_task ON task_history(task_id, revision);
CREATE INDEX idx_history_revision ON task_history(revision);
CREATE INDEX idx_history_time ON task_history(occurred_at DESC,id DESC);

CREATE TABLE backup_records_v8 (
    id TEXT PRIMARY KEY NOT NULL,
    filename TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL CHECK(kind IN('auto','manual','safety')),
    created_at TEXT NOT NULL,
    sha256 TEXT NOT NULL CHECK(length(sha256)=64),
    bytes INTEGER NOT NULL CHECK(bytes>=0),
    schema_version INTEGER NOT NULL CHECK(schema_version BETWEEN 1 AND 8)
) STRICT;
INSERT INTO backup_records_v8 SELECT * FROM backup_records;
DROP TABLE backup_records;
ALTER TABLE backup_records_v8 RENAME TO backup_records;

DELETE FROM schema_migrations WHERE version=9;
