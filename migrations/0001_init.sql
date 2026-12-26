-- migrations/0001_init.sql

-- Глобальные настройки (например, tg_enabled = "1" / "0")
CREATE TABLE settings (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
INSERT OR IGNORE INTO settings (key, value) VALUES ('tg_enabled', '1');

-- Пиксели (создаются вручную в админке или авто-добавляются при первом хите)
CREATE TABLE pixels (
  id         TEXT PRIMARY KEY,          -- например, "2026-12-alice.png"
  label      TEXT,                      -- человеческое название / тема письма
  recipient  TEXT,                      -- кому отправлено
  notify_tg  INTEGER NOT NULL DEFAULT 1,-- персональный тумблер пушей (1/0)
  created_at TEXT NOT NULL
);

-- Сырые события открытий/кликов
CREATE TABLE events (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  pixel_id   TEXT NOT NULL REFERENCES pixels(id),
  ts         INTEGER NOT NULL,          -- unix timestamp (удобно для матчинга по окну)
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

-- Импорт из Mailsuite CSV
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
