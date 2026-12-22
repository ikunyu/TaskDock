ALTER TABLE desktop_settings ADD COLUMN text_opacity INTEGER NOT NULL DEFAULT 100 CHECK (text_opacity BETWEEN 20 AND 100);
ALTER TABLE desktop_settings ADD COLUMN snap_edges INTEGER NOT NULL DEFAULT 1 CHECK (snap_edges IN (0,1));
ALTER TABLE desktop_settings ADD COLUMN snap_gap INTEGER NOT NULL DEFAULT 8 CHECK (snap_gap BETWEEN 0 AND 32);
ALTER TABLE desktop_settings ADD COLUMN frosted INTEGER NOT NULL DEFAULT 0 CHECK (frosted IN (0,1));
ALTER TABLE desktop_settings ADD COLUMN always_above INTEGER NOT NULL DEFAULT 0 CHECK (always_above IN (0,1));
ALTER TABLE desktop_settings ADD COLUMN alert_mode INTEGER NOT NULL DEFAULT 0 CHECK (alert_mode BETWEEN 0 AND 2);
ALTER TABLE desktop_settings ADD COLUMN alert_seconds INTEGER NOT NULL DEFAULT 12 CHECK (alert_seconds BETWEEN 5 AND 60);

CREATE TABLE backup_records_v10 (
    id TEXT PRIMARY KEY NOT NULL,
    filename TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL CHECK(kind IN('auto','manual','safety')),
    created_at TEXT NOT NULL,
    sha256 TEXT NOT NULL CHECK(length(sha256)=64),
    bytes INTEGER NOT NULL CHECK(bytes>=0),
    schema_version INTEGER NOT NULL CHECK(schema_version BETWEEN 1 AND 10)
) STRICT;
INSERT INTO backup_records_v10 SELECT * FROM backup_records;
DROP TABLE backup_records;
ALTER TABLE backup_records_v10 RENAME TO backup_records;
