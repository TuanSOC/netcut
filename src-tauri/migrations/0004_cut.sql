-- Active ARP cuts: one row per device that is cut off right now. The row
-- disappears when the cut is lifted. If the app stops without restoring
-- (crash, power loss), the next start sends restore frames from these exact
-- addresses and deletes the row, so no device stays cut by a dead session.
CREATE TABLE IF NOT EXISTS cuts (
    device_id    INTEGER PRIMARY KEY REFERENCES devices (id) ON DELETE CASCADE,
    interface_id TEXT NOT NULL,
    victim_ip    TEXT NOT NULL,
    victim_mac   TEXT NOT NULL,
    gateway_ip   TEXT NOT NULL,
    gateway_mac  TEXT NOT NULL,
    started_at   INTEGER NOT NULL,
    actor        TEXT NOT NULL
);
