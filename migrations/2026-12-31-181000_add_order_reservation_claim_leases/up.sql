ALTER TABLE order_reservation_attempts
    ADD COLUMN claimed_until TIMESTAMPTZ,
    ADD COLUMN claim_token UUID,
    ADD CONSTRAINT ck_order_reservation_attempts_claim_lease
        CHECK ((claimed_until IS NULL) = (claim_token IS NULL));

DROP INDEX IF EXISTS idx_order_reservation_attempts_recovery;

CREATE INDEX idx_order_reservation_attempts_recovery
    ON order_reservation_attempts (status, claimed_until, created_at)
    WHERE status IN ('pending', 'reserving', 'compensating');
