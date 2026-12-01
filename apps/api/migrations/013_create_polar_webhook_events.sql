CREATE TABLE IF NOT EXISTS polar_webhook_events (
    webhook_id TEXT PRIMARY KEY,
    received_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
