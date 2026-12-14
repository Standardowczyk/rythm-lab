CREATE TABLE IF NOT EXISTS reservations (
    id UUID PRIMARY KEY,
    part_id INTEGER NOT NULL REFERENCES parts(id),
    customer_session VARCHAR(128) NOT NULL,
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    status VARCHAR(32) NOT NULL DEFAULT 'ACTIVE',
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Speeds up the background worker searching for expired active reservations
CREATE INDEX IF NOT EXISTS idx_reservations_active_expires
    ON reservations (status, expires_at);
