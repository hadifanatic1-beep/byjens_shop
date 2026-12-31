DROP TRIGGER IF EXISTS trg_inventory_stock_reservation_events_no_truncate
    ON inventory_stock_reservation_events;
DROP TRIGGER IF EXISTS trg_inventory_stock_reservation_events_immutable
    ON inventory_stock_reservation_events;

DROP FUNCTION IF EXISTS prevent_inventory_stock_reservation_event_mutation();

DROP TABLE IF EXISTS inventory_stock_reservation_events;
DROP TABLE IF EXISTS inventory_stock_reservations;
