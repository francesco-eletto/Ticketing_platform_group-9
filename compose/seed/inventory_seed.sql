INSERT INTO holds (id_hold, id_user, status, expires_at) VALUES
    (9988, 1042, 'ACTIVE', NOW() + INTERVAL '2 hours')
ON CONFLICT (id_hold) DO NOTHING;

INSERT INTO seats (id_seat, id_event, id_sector, id_order, id_hold, seat_label, status) VALUES
    -- Sector 101 for 4711 event (on sale)
    (5001, 4711, 101, NULL, NULL, 'A1', 'FREE'),
    (5002, 4711, 101, NULL, 9988, 'A2', 'HELD'),
    (5003, 4711, 101, NULL, NULL, 'A3', 'FREE'),
    (5004, 4711, 101, NULL, NULL, 'A4', 'FREE'),
    -- Settore 102 dell'evento 4711
    (5010, 4711, 102, NULL, NULL, 'B1', 'FREE'),
    (5011, 4711, 102, NULL, NULL, 'B2', 'FREE'),
    -- Sector 201 for 4712 event (Not yet released: future release_timestamp)
    (6001, 4712, 201, NULL, NULL, 'P1', 'FREE'),
    (6002, 4712, 201, NULL, NULL, 'P2', 'FREE')
ON CONFLICT (id_seat) DO NOTHING;

SELECT setval(pg_get_serial_sequence('holds', 'id_hold'), COALESCE(MAX(id_hold), 1)) FROM holds;
SELECT setval(pg_get_serial_sequence('seats', 'id_seat'), COALESCE(MAX(id_seat), 1)) FROM seats;