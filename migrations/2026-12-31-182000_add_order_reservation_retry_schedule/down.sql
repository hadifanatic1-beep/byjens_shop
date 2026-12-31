DROP INDEX IF EXISTS idx_order_reservation_attempts_recovery;

ALTER TABLE order_reservation_attempts
    DROP COLUMN next_attempt_at;

CREATE INDEX idx_order_reservation_attempts_recovery
    ON order_reservation_attempts (status, claimed_until, created_at)
    WHERE status IN ('pending', 'reserving', 'compensating');
