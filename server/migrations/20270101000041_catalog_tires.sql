-- Tires: the most common ones for road, gravel and mountain bikes that their
-- makers sell today, and what kind of riding each is for.
--
-- An entry is the tread, without casing, compound, width and wheel size: most
-- come in several, and who rides one thinks of a "Magic Mary". So there is a
-- subtype only where the maker sells the tire in one form.

-- The riding an entry is made for, as its maker sorts it. Helps to choose;
-- nothing is refused for it. Mirrored by the Rust enum CatalogCategory
-- (crates/domain/src/part.rs); change both together.
ALTER TABLE catalog_item
    ADD COLUMN category text CHECK (category IN ('road', 'gravel', 'mtb'));

INSERT INTO catalog_brand (name) VALUES
    ('Bontrager'), ('Continental'), ('Hutchinson'), ('Maxxis'), ('Michelin'),
    ('Panaracer'), ('Pirelli'), ('Schwalbe'), ('Specialized'), ('TUFO'),
    ('Vittoria'), ('WTB')
ON CONFLICT DO NOTHING;

INSERT INTO catalog_item (type, category, brand, model, subtype, verified)
SELECT 'tire', category, brand, model, subtype, true
FROM (VALUES
    -- https://www.continental-tires.com/products/bicycle/road-tires/
    ('road',   'Continental', 'Grand Prix 5000 S TR',  'tubeless'),
    ('road',   'Continental', 'Grand Prix 5000 AS TR', 'tubeless'),
    ('road',   'Continental', 'Grand Prix 5000',       'clincher'),
    ('road',   'Continental', 'Grand Prix 4-Season',   NULL),
    ('road',   'Continental', 'Aero 111',              NULL),
    ('road',   'Continental', 'Gatorskin',             NULL),
    ('road',   'Continental', 'Ultra Sport III',       NULL),
    -- https://www.schwalbe.com/en/bike-tires/road/
    ('road',   'Schwalbe',    'PRO One Tubeless',      'tubeless'),
    ('road',   'Schwalbe',    'PRO One',               'clincher'),
    ('road',   'Schwalbe',    'One Tubeless',          'tubeless'),
    ('road',   'Schwalbe',    'One',                   'clincher'),
    -- https://vittoria.com/collections/bike-tires
    ('road',   'Vittoria',    'Corsa PRO',             NULL),
    ('road',   'Vittoria',    'Corsa PRO Control',     'tubeless'),
    ('road',   'Vittoria',    'Corsa N.EXT',           NULL),
    ('road',   'Vittoria',    'Rubino',                NULL),
    -- https://www.pirelli.com/tires/en-us/bike/tires
    ('road',   'Pirelli',     'P ZERO Race TLR',       'tubeless'),
    ('road',   'Pirelli',     'P ZERO Race',           'clincher'),
    -- https://www.michelinman.com/bicycle/browse-tires/all-tires
    ('road',   'Michelin',    'Power Cup TLR',         'tubeless'),
    ('road',   'Michelin',    'Pro5 TLR',              'tubeless'),
    -- https://www.specialized.com/us/en/s-works-turbo-tlr-race-tire/p/1000233005
    ('road',   'Specialized', 'S-Works Turbo TLR',     'tubeless'),

    -- https://www.continental-tires.com/products/bicycle/Terra/
    ('gravel', 'Continental', 'Terra Speed',           'tubeless'),
    ('gravel', 'Continental', 'Terra Trail',           'tubeless'),
    ('gravel', 'Continental', 'Terra Hardpack',        'tubeless'),
    ('gravel', 'Continental', 'Terra Competition',     NULL),
    -- https://www.schwalbe.com/en/bike-tires/gravel-cross/
    ('gravel', 'Schwalbe',    'G-One R',               'tubeless'),
    ('gravel', 'Schwalbe',    'G-One RS',              'tubeless'),
    ('gravel', 'Schwalbe',    'G-One RX',              'tubeless'),
    ('gravel', 'Schwalbe',    'G-One Overland',        'tubeless'),
    ('gravel', 'Schwalbe',    'G-One Allround',        NULL),
    -- https://vittoria.com/collections/gravel-bike-tires
    ('gravel', 'Vittoria',    'Terreno T10',           NULL),
    ('gravel', 'Vittoria',    'Terreno T30',           NULL),
    ('gravel', 'Vittoria',    'Terreno T50',           NULL),
    -- https://www.pirelli.com/tires/en-us/bike/tires/type/gravel
    ('gravel', 'Pirelli',     'Cinturato Gravel H',    NULL),
    ('gravel', 'Pirelli',     'Cinturato Gravel M',    NULL),
    -- https://www.panaracerusa.com/collections/tires
    ('gravel', 'Panaracer',   'GravelKing Slick',      'tubeless'),
    ('gravel', 'Panaracer',   'GravelKing SS',         'tubeless'),
    ('gravel', 'Panaracer',   'GravelKing SK',         'tubeless'),
    ('gravel', 'Panaracer',   'GravelKing X1',         'tubeless'),
    -- https://www.wtb.com/collections/gravel-cx-700c
    ('gravel', 'WTB',         'Riddler',               'tubeless'),
    ('gravel', 'WTB',         'Resolute',              'tubeless'),
    ('gravel', 'WTB',         'Raddler',               'tubeless'),
    ('gravel', 'WTB',         'Vulpine',               'tubeless'),
    -- https://www.maxxis.com/us/wp-content/uploads/sites/13/2026/04/2026-Maxxis-Bicycle-Catalog-web.pdf
    ('gravel', 'Maxxis',      'Rambler',               NULL),
    ('gravel', 'Maxxis',      'Ravager',               NULL),
    ('gravel', 'Maxxis',      'Reaver',                NULL),
    -- https://cycling.hutchinson.com/tyres/gravel/touareg/, .../caracal-race/
    ('gravel', 'Hutchinson',  'Touareg',               'tubeless'),
    ('gravel', 'Hutchinson',  'Caracal Race',          'tubeless'),
    -- https://www.tufo.com/en/gravel/
    ('gravel', 'TUFO',        'Gravel Thundero',       'tubeless'),
    -- https://www.michelinman.com/bicycle/tires/michelin-power-gravel
    ('gravel', 'Michelin',    'Power Gravel',          NULL),
    -- https://www.specialized.com/us/en/pathfinder-tlr-fast-gravel-tire/p/1000234189
    ('gravel', 'Specialized', 'Pathfinder',            NULL),
    -- https://www.trekbikes.com/us/en_US/equipment/cycling-components/bike-tires/c/E208/
    ('gravel', 'Bontrager',   'Girona',                NULL),

    -- The Maxxis catalog of 2026, as above.
    ('mtb',    'Maxxis',      'Minion DHF',            NULL),
    ('mtb',    'Maxxis',      'Minion DHR II',         NULL),
    ('mtb',    'Maxxis',      'Assegai',               'tubeless'),
    ('mtb',    'Maxxis',      'Dissector',             'tubeless'),
    ('mtb',    'Maxxis',      'High Roller',           'tubeless'),
    ('mtb',    'Maxxis',      'Forekaster',            NULL),
    ('mtb',    'Maxxis',      'Rekon',                 NULL),
    ('mtb',    'Maxxis',      'Rekon Race',            NULL),
    ('mtb',    'Maxxis',      'Ikon',                  NULL),
    ('mtb',    'Maxxis',      'Aspen',                 NULL),
    -- https://www.schwalbe.com/en/bike-tires/mtb/
    ('mtb',    'Schwalbe',    'Magic Mary',            NULL),
    ('mtb',    'Schwalbe',    'Albert',                NULL),
    ('mtb',    'Schwalbe',    'Nobby Nic',             NULL),
    ('mtb',    'Schwalbe',    'Wicked Will',           NULL),
    ('mtb',    'Schwalbe',    'Racing Ralph',          NULL),
    ('mtb',    'Schwalbe',    'Racing Ray',            NULL),
    -- https://www.continental-tires.com/products/bicycle/mtb-tires/
    ('mtb',    'Continental', 'Kryptotal-Fr',          'tubeless'),
    ('mtb',    'Continental', 'Kryptotal-Re',          'tubeless'),
    ('mtb',    'Continental', 'Argotal',               'tubeless'),
    ('mtb',    'Continental', 'Xynotal',               'tubeless'),
    ('mtb',    'Continental', 'Dubnital',              'tubeless'),
    ('mtb',    'Continental', 'Cross King',            NULL),
    -- https://vittoria.com/collections/bike-tires
    ('mtb',    'Vittoria',    'Mezcal',                NULL),
    ('mtb',    'Vittoria',    'Barzo',                 NULL),
    ('mtb',    'Vittoria',    'Mazza',                 'tubeless'),
    -- https://www.michelinman.com/bicycle/browse-tires/by-usage/mtb/enduro
    ('mtb',    'Michelin',    'Wild Enduro MS',        NULL),
    ('mtb',    'Michelin',    'Wild Enduro Rear',      NULL),
    -- https://www.wtb.com/collections/all-tires-updated
    ('mtb',    'WTB',         'Trail Boss',            NULL),
    ('mtb',    'WTB',         'Vigilante',             NULL),
    -- https://support.specialized.com/tires/en/treads-and-casings/mountain-tires
    ('mtb',    'Specialized', 'Ground Control',        NULL),
    ('mtb',    'Specialized', 'Purgatory',             NULL),
    ('mtb',    'Specialized', 'Eliminator',            NULL),
    ('mtb',    'Specialized', 'Butcher',               NULL),
    -- https://www.trekbikes.com/us/en_US/equipment/cycling-components/bike-tires/c/E208/
    ('mtb',    'Bontrager',   'Sainte-Anne',           NULL)
) AS tire (category, brand, model, subtype);
