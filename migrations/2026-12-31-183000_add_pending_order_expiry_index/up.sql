CREATE INDEX idx_orders_pending_payment_expiry
    ON orders (reservation_expires_at, id)
    WHERE status = 'pending_payment'
      AND reservation_expires_at IS NOT NULL;
