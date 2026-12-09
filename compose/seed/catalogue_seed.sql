INSERT INTO venues (id_venue, name, address, max_capacity) VALUES
    (1, 'Stadio Olimpico Grande Torino', 'Via Filadelfia 96, 10134 Torino TO, Italy', 28000),
    (2, 'Teatro Regio Torino', 'Piazza Castello 215, 10124 Torino TO, Italy', 1500)
ON CONFLICT (id_venue) DO NOTHING;

INSERT INTO seatingplans (id_seatingplan, id_venue, name) VALUES
    (10, 1, 'Configurazione Concerti Estivi'),
    (20, 2, 'Platea e Palchi Standard')
ON CONFLICT (id_seatingplan) DO NOTHING;

INSERT INTO sectors (id_sector, id_seatingplan, sector_label, capacity) VALUES
    (101, 10, 'Parterre in piedi', 5000),
    (102, 10, 'Tribuna numerata', 2500),
    (201, 20, 'Platea Centrale', 600)
ON CONFLICT (id_sector) DO NOTHING;

INSERT INTO events (
    id_event, name, id_seatingplan, local_start_time, venue_tz, thumbnail_path, release_timestamp, status
) VALUES
    (
        4711,
        'Concerto Rock Live',
        10,
        '2026-12-15 21:00:00',
        'Europe/Rome',
        '/images/events/rock_live_4711.jpg',
        '2026-06-15T10:00:00Z',
        'AVAILABLE'
    ),
    (
        4712,
        'Spettacolo Teatrale - Amleto',
        20,
        '2026-12-20 20:30:00',
        'Europe/Rome',
        '/images/events/amleto_4712.jpg',
        '2027-01-10T10:00:00Z',
        'PUBLISHED'
    ),
    (
        4713,
        'Festival Elettronica Torino',
        10,
        '2027-02-14 22:00:00',
        'Europe/Rome',
        '/images/events/elettronica_4713.jpg',
        '2026-11-01T09:00:00Z',
        'AVAILABLE'
    ),
    (
        4714,
        'Sinfonia d''Inverno',
        20,
        '2027-03-05 20:45:00',
        'Europe/Rome',
        '/images/events/sinfonia_4714.jpg',
        '2026-11-15T09:00:00Z',
        'AVAILABLE'
    )
ON CONFLICT (id_event) DO NOTHING;

-- Prices in cents (4550 -> 45.50 EUR)
INSERT INTO pricetiers (id_pricetier, id_event, id_sector, price, currency) VALUES
    (1, 4711, 101, 4550, 'EUR'),
    (2, 4711, 102, 7500, 'EUR'),
    (3, 4712, 201, 3500, 'EUR'),
    (4, 4713, 101, 5000, 'EUR'),
    (5, 4714, 201, 4000, 'EUR')
ON CONFLICT (id_pricetier) DO NOTHING;

-- Resynchronize the identity sequences after inserting rows with explicit IDs
SELECT setval(pg_get_serial_sequence('venues', 'id_venue'), COALESCE(MAX(id_venue), 1)) FROM venues;
SELECT setval(pg_get_serial_sequence('seatingplans', 'id_seatingplan'), COALESCE(MAX(id_seatingplan), 1)) FROM seatingplans;
SELECT setval(pg_get_serial_sequence('sectors', 'id_sector'), COALESCE(MAX(id_sector), 1)) FROM sectors;
SELECT setval(pg_get_serial_sequence('events', 'id_event'), COALESCE(MAX(id_event), 1)) FROM events;
SELECT setval(pg_get_serial_sequence('pricetiers', 'id_pricetier'), COALESCE(MAX(id_pricetier), 1)) FROM pricetiers;