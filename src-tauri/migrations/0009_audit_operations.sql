-- Scheduling has written reminder and recurrence audit rows since Schema 4, but
-- the original task_history CHECK still only allowed the task/category
-- operations. Every such insert aborted its transaction, so a recurrence pass
-- never produced the next occurrence and a reminder claim never completed.
-- Widen the allowed set; existing rows and history content stay untouched.
CREATE TABLE task_history_v9 (
    id TEXT PRIMARY KEY NOT NULL,
    transaction_id TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    entity_type TEXT NOT NULL CHECK (entity_type IN ('task','category')),
    entity_id TEXT NOT NULL,
    task_id TEXT REFERENCES tasks(id) ON DELETE RESTRICT,
    operation TEXT NOT NULL CHECK (operation IN (
        'create','update','complete','reopen','delete','restore',
        'category_create','category_update','category_delete','category_unlink',
        'reminder_claim','reminder_snooze','reminder_dismiss',
        'recurrence_generate','recurrence_supersede'
    )),
    before_json TEXT CHECK (before_json IS NULL OR json_valid(before_json)),
    after_json TEXT NOT NULL CHECK (json_valid(after_json)),
    occurred_at TEXT NOT NULL
) STRICT;
INSERT INTO task_history_v9 SELECT * FROM task_history;
DROP TABLE task_history;
ALTER TABLE task_history_v9 RENAME TO task_history;
CREATE INDEX idx_history_task ON task_history(task_id, revision);
CREATE INDEX idx_history_revision ON task_history(revision);
CREATE INDEX idx_history_time ON task_history(occurred_at DESC,id DESC);

CREATE TABLE backup_records_v9 (
    id TEXT PRIMARY KEY NOT NULL,
    filename TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL CHECK(kind IN('auto','manual','safety')),
    created_at TEXT NOT NULL,
    sha256 TEXT NOT NULL CHECK(length(sha256)=64),
    bytes INTEGER NOT NULL CHECK(bytes>=0),
    schema_version INTEGER NOT NULL CHECK(schema_version BETWEEN 1 AND 9)
) STRICT;
INSERT INTO backup_records_v9 SELECT * FROM backup_records;
DROP TABLE backup_records;
ALTER TABLE backup_records_v9 RENAME TO backup_records;
