CREATE TABLE IF NOT EXISTS dns_queries (
    id         INTEGER PRIMARY KEY,
    device_id  INTEGER NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    domain     TEXT    NOT NULL,
    query_type TEXT    NOT NULL DEFAULT 'A',
    count      INTEGER NOT NULL DEFAULT 1,
    first_seen INTEGER NOT NULL,
    last_seen  INTEGER NOT NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_dns_device_domain ON dns_queries(device_id, domain);
CREATE INDEX IF NOT EXISTS idx_dns_last_seen ON dns_queries(last_seen);
