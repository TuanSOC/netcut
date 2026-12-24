CREATE TABLE IF NOT EXISTS device_traffic (
    id          INTEGER PRIMARY KEY,
    device_id   INTEGER NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    at          INTEGER NOT NULL,
    rx_delta    INTEGER NOT NULL,
    tx_delta    INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_device_traffic_device_at ON device_traffic(device_id, at);
