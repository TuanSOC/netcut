-- Richer device detail gathered during a full scan, plus a short latency history.
-- Nothing here is enforced; it only records what was observed.

ALTER TABLE devices ADD COLUMN open_ports TEXT NOT NULL DEFAULT '[]';
ALTER TABLE devices ADD COLUMN os_hint TEXT;

CREATE TABLE latency_history (
    device_id INTEGER NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    at        INTEGER NOT NULL,
    rtt_ms    INTEGER NOT NULL,
    PRIMARY KEY (device_id, at)
) WITHOUT ROWID;
