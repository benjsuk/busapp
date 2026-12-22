CREATE TABLE IF NOT EXISTS shared_journeys (
 id TEXT PRIMARY KEY,
 payload TEXT NOT NULL,
 expires INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS shared_journeys_expiry ON shared_journeys(expires);
