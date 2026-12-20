-- Creates the `orders` table for finalized, paid reservations.
-- Unique constraints on `idempotency_key` and `reservation_id` guarantee
-- at the database level that a single reservation can never be paid twice.

CREATE TABLE IF NOT EXISTS orders (
    id UUID PRIMARY KEY,
    reservation_id UUID UNIQUE NOT NULL REFERENCES reservations(id),
    idempotency_key VARCHAR(128) UNIQUE NOT NULL,
    part_id INTEGER NOT NULL REFERENCES parts(id),
    customer_session VARCHAR(128) NOT NULL,
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    -- Server-calculated total in minor currency units (grosze)
    total_grosze BIGINT NOT NULL CHECK (total_grosze >= 0),
    status VARCHAR(32) NOT NULL DEFAULT 'PAID',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
