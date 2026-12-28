-- migrations/0003_recipient_behaviors.sql
-- Recipient email-client behavior profiles (keyed by exact email without canonicalization)

ALTER TABLE mailsuite_events ADD COLUMN recipient_email TEXT;

CREATE TABLE recipient_behaviors (
  email        TEXT PRIMARY KEY,          -- exact email string without canonicalization
  total_events INTEGER NOT NULL DEFAULT 0,
  clients_json TEXT NOT NULL,             -- JSON map: client_id -> { label, count, probability, last_ts, last_utc }
  updated_at   TEXT NOT NULL
);
