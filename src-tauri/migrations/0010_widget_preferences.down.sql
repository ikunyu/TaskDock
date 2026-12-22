-- Refuse downgrade while Schema 10 backups are registered. Do not orphan files.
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

ALTER TABLE desktop_settings DROP COLUMN text_opacity;
ALTER TABLE desktop_settings DROP COLUMN snap_edges;
ALTER TABLE desktop_settings DROP COLUMN snap_gap;
ALTER TABLE desktop_settings DROP COLUMN frosted;
ALTER TABLE desktop_settings DROP COLUMN always_above;
ALTER TABLE desktop_settings DROP COLUMN alert_mode;
ALTER TABLE desktop_settings DROP COLUMN alert_seconds;
DELETE FROM schema_migrations WHERE version=10;
