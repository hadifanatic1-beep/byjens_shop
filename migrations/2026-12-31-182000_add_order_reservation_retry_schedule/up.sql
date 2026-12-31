ALTER TABLE order_reservation_attempts
    ADD COLUMN next_attempt_at TIMESTAMPTZ NOT NULL DEFAULT NOW();

DROP INDEX IF EXISTS idx_order_reservation_attempts_recovery;

CREATE INDEX idx_order_reservation_attempts_recovery
    ON order_reservation_attempts (status, next_attempt_at, created_at)
    WHERE status IN ('pending', 'reserving', 'compensating');
