-- migrations/0002_event_details.sql
-- Store full request headers and geolocation fields from LogEntry

ALTER TABLE events ADD COLUMN path TEXT;
ALTER TABLE events ADD COLUMN xff TEXT;
ALTER TABLE events ADD COLUMN xrip TEXT;
ALTER TABLE events ADD COLUMN via TEXT;
ALTER TABLE events ADD COLUMN forwarded TEXT;
ALTER TABLE events ADD COLUMN region TEXT;
ALTER TABLE events ADD COLUMN postal TEXT;
ALTER TABLE events ADD COLUMN lang TEXT;
