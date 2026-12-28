-- migrations/0004_behavior_indexes.sql
-- Indexes for O(log N) per-email behavior updates and pixel-to-mailsuite joins

CREATE INDEX IF NOT EXISTS idx_ms_recipient_email ON mailsuite_events(recipient_email);
CREATE INDEX IF NOT EXISTS idx_ms_matched_event ON mailsuite_events(matched_event_id);
