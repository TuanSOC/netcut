CREATE TABLE IF NOT EXISTS schedules (
    id         INTEGER PRIMARY KEY,
    device_id  INTEGER NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    action     TEXT    NOT NULL CHECK(action IN ('cut','block')),
    cron_days  INTEGER NOT NULL DEFAULT 127,
    start_min  INTEGER NOT NULL CHECK(start_min >= 0 AND start_min < 1440),
    end_min    INTEGER NOT NULL CHECK(end_min   >= 0 AND end_min   < 1440),
    enabled    INTEGER NOT NULL DEFAULT 1,
    created_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_schedules_device ON schedules(device_id);
