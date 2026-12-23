-- All timestamps are Unix milliseconds (UTC).
CREATE TABLE devices (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    -- MAC when known, otherwise "ip:<cidr>:<address>".
    identity_key   TEXT NOT NULL UNIQUE,
    ip             TEXT NOT NULL,
    other_ips      TEXT NOT NULL DEFAULT '[]',
    ipv6           TEXT NOT NULL DEFAULT '[]',
    mac            TEXT,
    mac_randomized INTEGER NOT NULL DEFAULT 0,
    hostname       TEXT,
    vendor         TEXT,
    name           TEXT,
    description    TEXT NOT NULL DEFAULT '',
    category       TEXT NOT NULL DEFAULT 'unknown',
    category_by_user INTEGER NOT NULL DEFAULT 0,
    trust          TEXT NOT NULL DEFAULT 'unknown' CHECK (trust IN ('unknown', 'trusted', 'flagged')),
    group_name     TEXT,
    network_cidr   TEXT NOT NULL,
    method         TEXT NOT NULL,
    confidence     TEXT NOT NULL,
    online         INTEGER NOT NULL DEFAULT 1,
    misses         INTEGER NOT NULL DEFAULT 0,
    is_gateway     INTEGER NOT NULL DEFAULT 0,
    is_local       INTEGER NOT NULL DEFAULT 0,
    rtt_ms         INTEGER,
    first_seen     INTEGER NOT NULL,
    last_seen      INTEGER NOT NULL
);
CREATE INDEX idx_devices_network ON devices (network_cidr, ip);

CREATE TABLE device_tags (
    device_id INTEGER NOT NULL REFERENCES devices (id) ON DELETE CASCADE,
    tag       TEXT NOT NULL,
    PRIMARY KEY (device_id, tag)
) WITHOUT ROWID;

-- One row per change (not per poll), which is the device history.
CREATE TABLE device_observations (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id INTEGER NOT NULL REFERENCES devices (id) ON DELETE CASCADE,
    at        INTEGER NOT NULL,
    kind      TEXT NOT NULL,
    ip        TEXT,
    mac       TEXT,
    detail    TEXT
);
CREATE INDEX idx_observations_device ON device_observations (device_id, at DESC);

-- Which MAC last answered for an address; the basis of ARP change detection.
CREATE TABLE ip_bindings (
    network_cidr TEXT NOT NULL,
    ip           TEXT NOT NULL,
    mac          TEXT NOT NULL,
    previous_mac TEXT,
    changed_at   INTEGER NOT NULL,
    last_seen    INTEGER NOT NULL,
    PRIMARY KEY (network_cidr, ip)
) WITHOUT ROWID;

CREATE TABLE network_interfaces (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    description TEXT NOT NULL,
    kind        TEXT NOT NULL,
    mac         TEXT,
    details     TEXT NOT NULL,
    first_seen  INTEGER NOT NULL,
    last_seen   INTEGER NOT NULL
) WITHOUT ROWID;

CREATE TABLE alerts (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    at           INTEGER NOT NULL,
    kind         TEXT NOT NULL,
    severity     TEXT NOT NULL CHECK (severity IN ('INFO', 'LOW', 'MEDIUM', 'HIGH', 'CRITICAL')),
    evidence     TEXT NOT NULL,
    device_id    INTEGER REFERENCES devices (id) ON DELETE SET NULL,
    dedupe_key   TEXT NOT NULL,
    acknowledged INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX idx_alerts_at ON alerts (at DESC);
CREATE INDEX idx_alerts_dedupe ON alerts (dedupe_key, at DESC);

CREATE TABLE scan_sessions (
    id             TEXT PRIMARY KEY,
    cidr           TEXT NOT NULL,
    interface_name TEXT NOT NULL,
    origin         TEXT NOT NULL,
    status         TEXT NOT NULL,
    started_at     INTEGER NOT NULL,
    finished_at    INTEGER,
    hosts_total    INTEGER NOT NULL,
    hosts_scanned  INTEGER NOT NULL DEFAULT 0,
    hosts_found    INTEGER NOT NULL DEFAULT 0,
    new_devices    INTEGER NOT NULL DEFAULT 0,
    error          TEXT
) WITHOUT ROWID;
CREATE INDEX idx_scans_started ON scan_sessions (started_at DESC);

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) WITHOUT ROWID;

-- One-minute averages of this computer's adapters.
CREATE TABLE traffic_history (
    interface_id TEXT NOT NULL,
    at           INTEGER NOT NULL,
    rx_bps       REAL NOT NULL,
    tx_bps       REAL NOT NULL,
    PRIMARY KEY (interface_id, at)
) WITHOUT ROWID;
