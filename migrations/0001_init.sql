-- migrations/0001_init.sql

-- Global settings (e.g. tg_enabled = "1" / "0")
CREATE TABLE settings (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
INSERT OR IGNORE INTO settings (key, value) VALUES ('tg_enabled', '1');

-- Tracking pixels (auto-created on first event hit)
CREATE TABLE pixels (
  id         TEXT PRIMARY KEY,          -- e.g. "2026-12-alice.png"
  label      TEXT,                      -- human-readable name / email subject
  recipient  TEXT,                      -- recipient(s)
  notify_tg  INTEGER NOT NULL DEFAULT 1,-- per-pixel Telegram notification toggle (1/0)
  created_at TEXT NOT NULL
);

-- Raw open/click events
CREATE TABLE events (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  pixel_id   TEXT NOT NULL REFERENCES pixels(id),
  ts         INTEGER NOT NULL,          -- unix timestamp in seconds (for window matching)
  time_utc   TEXT NOT NULL,
  ip         TEXT,
  country    TEXT,
  city       TEXT,
  isp        TEXT,
  asn        INTEGER,
  ua         TEXT,
  referer    TEXT
);
CREATE INDEX idx_events_pixel_ts ON events(pixel_id, ts DESC);

-- Imported Mailsuite events (PDF / CSV / text)
CREATE TABLE mailsuite_events (
  id               INTEGER PRIMARY KEY AUTOINCREMENT,
  ts               INTEGER NOT NULL,
  time_utc         TEXT NOT NULL,
  recipient        TEXT,
  subject          TEXT,
  event_type       TEXT,                -- open / click
  matched_event_id INTEGER REFERENCES events(id)
);
CREATE INDEX idx_ms_ts ON mailsuite_events(ts);
