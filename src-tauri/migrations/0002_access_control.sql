ALTER TABLE devices ADD COLUMN owner TEXT;

-- Management interfaces the administrator connected. One per network.
CREATE TABLE routers (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    kind         TEXT NOT NULL CHECK (kind IN ('mikrotik', 'openwrt', 'unifi')),
    network_cidr TEXT NOT NULL UNIQUE,
    base_url     TEXT NOT NULL,
    username     TEXT NOT NULL,
    -- Encrypted with Windows DPAPI for the current user.
    secret       BLOB NOT NULL,
    site         TEXT NOT NULL DEFAULT 'default',
    cert_sha256  TEXT,
    identity     TEXT NOT NULL,
    last_ok_at   INTEGER,
    last_error   TEXT
);

-- What the administrator wants. "open" rows exist only until the router
-- confirms that the block is gone.
CREATE TABLE access_policies (
    device_id  INTEGER PRIMARY KEY REFERENCES devices (id) ON DELETE CASCADE,
    mode       TEXT NOT NULL CHECK (mode IN ('blocked', 'quarantined', 'allowed_until', 'scheduled', 'open')),
    until      INTEGER,
    days       INTEGER NOT NULL DEFAULT 127,
    start_min  INTEGER NOT NULL DEFAULT 0,
    end_min    INTEGER NOT NULL DEFAULT 0,
    reason     TEXT NOT NULL DEFAULT '',
    actor      TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    -- What the router last said.
    state      TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'confirmed', 'failed')),
    blocked    INTEGER NOT NULL DEFAULT 0,
    error      TEXT,
    checked_at INTEGER
);

CREATE TABLE audit_log (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    at           INTEGER NOT NULL,
    actor        TEXT NOT NULL,
    action       TEXT NOT NULL,
    device_id    INTEGER REFERENCES devices (id) ON DELETE SET NULL,
    -- Kept as text so the entry stays readable after the device is deleted.
    target       TEXT NOT NULL,
    reason       TEXT NOT NULL DEFAULT '',
    policy_before TEXT,
    policy_after TEXT,
    result       TEXT NOT NULL CHECK (result IN ('pending', 'confirmed', 'failed')),
    error        TEXT,
    undone       INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX idx_audit_at ON audit_log (at DESC);
