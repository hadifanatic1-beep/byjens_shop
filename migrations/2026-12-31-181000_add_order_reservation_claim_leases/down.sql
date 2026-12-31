DROP INDEX IF EXISTS idx_order_reservation_attempts_recovery;

CREATE INDEX idx_order_reservation_attempts_recovery
    ON order_reservation_attempts (status, updated_at)
    WHERE status IN ('pending', 'reserving', 'compensating');

ALTER TABLE order_reservation_attempts
    DROP CONSTRAINT IF EXISTS ck_order_reservation_attempts_claim_lease,
    DROP COLUMN IF EXISTS claim_token,
    DROP COLUMN IF EXISTS claimed_until;
