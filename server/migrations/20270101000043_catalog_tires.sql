-- Tires: the most common ones for road, gravel and mountain bikes that their
-- makers sell today, and what kind of riding each is for.
--
-- An entry is the tread, without casing, compound, width and wheel size: most
-- come in several, and who rides one thinks of a "Magic Mary". The subtype is
-- "tubeless" when the maker sells it ready for that in at least one version
-- (TLR, TLE, TR, TCS), and "clincher" when it always needs a tube.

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
    -- https://www.schwalbe.com/en/bike-tires/road/
    ('road',   'Schwalbe',    'PRO One Tubeless',       'tubeless'),
    ('road',   'Schwalbe',    'PRO One TT',             'tubeless'),
    ('road',   'Schwalbe',    'PRO One Aero Front',     'tubeless'),
    ('road',   'Schwalbe',    'PRO One Aero Rear',      'tubeless'),
    ('road',   'Schwalbe',    'PRO One Allroad',        'tubeless'),
    ('road',   'Schwalbe',    'One Tubeless',           'tubeless'),
    ('road',   'Schwalbe',    'One 365 Tubeless',       'tubeless'),
    ('road',   'Schwalbe',    'PRO One',                'clincher'),
    ('road',   'Schwalbe',    'One',                    'clincher'),
    ('road',   'Schwalbe',    'One 365',                'clincher'),
    ('road',   'Schwalbe',    'One Plus',               'clincher'),
    ('road',   'Schwalbe',    'Lugano II',              'clincher'),
    ('road',   'Schwalbe',    'Lugano II Endurance',    'clincher'),
    -- https://www.maxxis.com/us/wp-content/uploads/sites/13/2026/04/2026-Maxxis-Bicycle-Catalog-web.pdf
    ('road',   'Maxxis',      'High Road',              'tubeless'),
    ('road',   'Maxxis',      'High Road SL',           'tubeless'),
    ('road',   'Maxxis',      'Re-Fuse',                'tubeless'),
    ('road',   'Maxxis',      'Pursuer',                'clincher'),
    -- https://www.continental-tires.com/products/bicycle/road-tires/
    ('road',   'Continental', 'Grand Prix 5000 S TR',   'tubeless'),
    ('road',   'Continental', 'Grand Prix 5000 AS TR',  'tubeless'),
    ('road',   'Continental', 'Grand Prix 5000 TT TR',  'tubeless'),
    ('road',   'Continental', 'Grand Prix TR',          'tubeless'),
    ('road',   'Continental', 'Aero 111',               'tubeless'),
    ('road',   'Continental', 'Grand Prix 5000',        'clincher'),
    ('road',   'Continental', 'Grand Prix',             'clincher'),
    ('road',   'Continental', 'Grand Prix 4-Season',    'clincher'),
    ('road',   'Continental', 'Gatorskin',              'clincher'),
    ('road',   'Continental', 'Ultra Sport III',        'clincher'),
    ('road',   'Continental', 'Grand Sport Race',       'clincher'),
    -- https://vittoria.com/collections/racing-bike-tires, .../bike-tires
    ('road',   'Vittoria',    'Corsa PRO',              'tubeless'),
    ('road',   'Vittoria',    'Corsa PRO Control',      'tubeless'),
    ('road',   'Vittoria',    'Corsa PRO Speed',        'tubeless'),
    ('road',   'Vittoria',    'Corsa N.EXT',            'tubeless'),
    ('road',   'Vittoria',    'Rubino',                 'tubeless'),
    ('road',   'Vittoria',    'RideArmor',              'tubeless'),
    ('road',   'Vittoria',    'Zaffiro',                'clincher'),
    ('road',   'Vittoria',    'Zaffiro EVO',            'clincher'),
    -- https://www.pirelli.com/tires/en-us/bike/tires
    ('road',   'Pirelli',     'P ZERO Race TLR',        'tubeless'),
    ('road',   'Pirelli',     'P ZERO Race',            'clincher'),
    -- https://www.michelinman.com/bicycle/browse-tires/all-tires
    ('road',   'Michelin',    'Power Cup TLR',          'tubeless'),
    ('road',   'Michelin',    'Pro5 TLR',               'tubeless'),
    -- https://www.specialized.com/us/en/s-works-turbo-tlr-race-tire/p/1000233005
    ('road',   'Specialized', 'S-Works Turbo TLR',      'tubeless'),

    -- https://www.schwalbe.com/en/bike-tires/gravel-cross/
    ('gravel', 'Schwalbe',    'G-One R',                'tubeless'),
    ('gravel', 'Schwalbe',    'G-One RS',               'tubeless'),
    ('gravel', 'Schwalbe',    'G-One RX',               'tubeless'),
    ('gravel', 'Schwalbe',    'G-One Speed',            'tubeless'),
    ('gravel', 'Schwalbe',    'G-One Overland',         'tubeless'),
    ('gravel', 'Schwalbe',    'G-One Overland 365',     'tubeless'),
    ('gravel', 'Schwalbe',    'G-One Allround',         'tubeless'),
    ('gravel', 'Schwalbe',    'X-One R',                'tubeless'),
    ('gravel', 'Schwalbe',    'X-One RS',               'tubeless'),
    ('gravel', 'Schwalbe',    'X-One RX',               'tubeless'),
    ('gravel', 'Schwalbe',    'G-One Comp',             'clincher'),
    ('gravel', 'Schwalbe',    'G-One Comp Plus',        'clincher'),
    -- The Maxxis catalog of 2026, as above.
    ('gravel', 'Maxxis',      'Rambler',                'tubeless'),
    ('gravel', 'Maxxis',      'Ravager',                'tubeless'),
    ('gravel', 'Maxxis',      'Reaver',                 'tubeless'),
    ('gravel', 'Maxxis',      'Receptor',               'tubeless'),
    ('gravel', 'Maxxis',      'Detonator',              'clincher'),
    ('gravel', 'Maxxis',      'DTR-1',                  'clincher'),
    -- https://www.continental-tires.com/products/bicycle/Terra/
    ('gravel', 'Continental', 'Terra Speed',            'tubeless'),
    ('gravel', 'Continental', 'Terra Trail',            'tubeless'),
    ('gravel', 'Continental', 'Terra Hardpack',         'tubeless'),
    ('gravel', 'Continental', 'Terra Competition',      'tubeless'),
    ('gravel', 'Continental', 'Terra Adventure',        'tubeless'),
    -- https://vittoria.com/collections/gravel-bike-tires, .../bike-tires
    ('gravel', 'Vittoria',    'Terreno T10',            'tubeless'),
    ('gravel', 'Vittoria',    'Terreno T30',            'tubeless'),
    ('gravel', 'Vittoria',    'Terreno T50',            'tubeless'),
    ('gravel', 'Vittoria',    'Terreno T60',            'tubeless'),
    ('gravel', 'Vittoria',    'Terreno T70',            'tubeless'),
    ('gravel', 'Vittoria',    'Terreno T80',            'tubeless'),
    ('gravel', 'Vittoria',    'Terreno T90',            'tubeless'),
    ('gravel', 'Vittoria',    'Terreno PRO T10',        'tubeless'),
    ('gravel', 'Vittoria',    'Terreno PRO T30',        'tubeless'),
    ('gravel', 'Vittoria',    'Terreno PRO T50',        'tubeless'),
    ('gravel', 'Vittoria',    'Terreno PRO T60',        'tubeless'),
    ('gravel', 'Vittoria',    'Terreno Dry',            'tubeless'),
    ('gravel', 'Vittoria',    'Terreno Mix',            'tubeless'),
    ('gravel', 'Vittoria',    'Terreno Wet',            'tubeless'),
    ('gravel', 'Vittoria',    'Terreno Zero',           'tubeless'),
    -- https://www.pirelli.com/tires/en-us/bike/tires/type/gravel
    ('gravel', 'Pirelli',     'Cinturato Gravel H',     'tubeless'),
    ('gravel', 'Pirelli',     'Cinturato Gravel M',     'tubeless'),
    -- https://www.panaracerusa.com/collections/tires
    ('gravel', 'Panaracer',   'GravelKing Slick',       'tubeless'),
    ('gravel', 'Panaracer',   'GravelKing SS',          'tubeless'),
    ('gravel', 'Panaracer',   'GravelKing SK',          'tubeless'),
    ('gravel', 'Panaracer',   'GravelKing X1',          'tubeless'),
    -- https://www.wtb.com/collections/gravel-cx-700c
    ('gravel', 'WTB',         'Riddler',                'tubeless'),
    ('gravel', 'WTB',         'Resolute',               'tubeless'),
    ('gravel', 'WTB',         'Raddler',                'tubeless'),
    ('gravel', 'WTB',         'Vulpine',                'tubeless'),
    -- https://cycling.hutchinson.com/tyres/gravel/touareg/, .../caracal-race/
    ('gravel', 'Hutchinson',  'Touareg',                'tubeless'),
    ('gravel', 'Hutchinson',  'Caracal Race',           'tubeless'),
    -- https://www.tufo.com/en/gravel/
    ('gravel', 'TUFO',        'Gravel Thundero',        'tubeless'),
    -- https://www.michelin.co.uk/bicycle/advice-bicycle/choose-bike-tyre/gravel-tyres
    ('gravel', 'Michelin',    'Power Gravel',           'tubeless'),
    -- https://www.specialized.com/us/en/pathfinder-tlr-fast-gravel-tire/p/1000234189
    ('gravel', 'Specialized', 'Pathfinder',             'tubeless'),
    -- https://www.trekbikes.com/us/en_US/equipment/cycling-components/bike-tires/c/E208/
    ('gravel', 'Bontrager',   'Girona',                 'tubeless'),

    -- https://www.schwalbe.com/en/bike-tires/mtb/
    ('mtb',    'Schwalbe',    'Magic Mary',             'tubeless'),
    ('mtb',    'Schwalbe',    'Albert',                 'tubeless'),
    ('mtb',    'Schwalbe',    'Nobby Nic',              'tubeless'),
    ('mtb',    'Schwalbe',    'Wicked Will',            'tubeless'),
    ('mtb',    'Schwalbe',    'Racing Ralph',           'tubeless'),
    ('mtb',    'Schwalbe',    'Racing Ray',             'tubeless'),
    ('mtb',    'Schwalbe',    'Rick XC Pro',            'tubeless'),
    ('mtb',    'Schwalbe',    'Rocket Ron',             'tubeless'),
    ('mtb',    'Schwalbe',    'Thunder Burt',           'tubeless'),
    ('mtb',    'Schwalbe',    'Romy',                   'tubeless'),
    ('mtb',    'Schwalbe',    'Tacky Chan',             'tubeless'),
    ('mtb',    'Schwalbe',    'Big Betty',              'tubeless'),
    ('mtb',    'Schwalbe',    'Dirty Dan',              'tubeless'),
    ('mtb',    'Schwalbe',    'Eddy Current',           'tubeless'),
    ('mtb',    'Schwalbe',    'Shredda F',              'tubeless'),
    ('mtb',    'Schwalbe',    'Shredda R',              'tubeless'),
    ('mtb',    'Schwalbe',    'Al Mighty',              'tubeless'),
    ('mtb',    'Schwalbe',    'Jumbo Jim',              'tubeless'),
    ('mtb',    'Schwalbe',    'Rapid Rob',              'clincher'),
    ('mtb',    'Schwalbe',    'Smart Sam',              'clincher'),
    ('mtb',    'Schwalbe',    'Smart Sam Plus',         'clincher'),
    ('mtb',    'Schwalbe',    'Tough Tom',              'clincher'),
    -- The Maxxis catalog of 2026, as above.
    ('mtb',    'Maxxis',      'Minion DHF',             'tubeless'),
    ('mtb',    'Maxxis',      'Minion DHR II',          'tubeless'),
    ('mtb',    'Maxxis',      'Assegai',                'tubeless'),
    ('mtb',    'Maxxis',      'Dissector',              'tubeless'),
    ('mtb',    'Maxxis',      'High Roller',            'tubeless'),
    ('mtb',    'Maxxis',      'Shorty',                 'tubeless'),
    ('mtb',    'Maxxis',      'Wetscream',              'tubeless'),
    ('mtb',    'Maxxis',      'Aggressor',              'tubeless'),
    ('mtb',    'Maxxis',      'Forekaster',             'tubeless'),
    ('mtb',    'Maxxis',      'Rekon',                  'tubeless'),
    ('mtb',    'Maxxis',      'Rekon Race',             'tubeless'),
    ('mtb',    'Maxxis',      'Ikon',                   'tubeless'),
    ('mtb',    'Maxxis',      'Aspen',                  'tubeless'),
    ('mtb',    'Maxxis',      'Aspen ST',               'tubeless'),
    ('mtb',    'Maxxis',      'Aspen AT',               'tubeless'),
    ('mtb',    'Maxxis',      'Severe',                 'tubeless'),
    ('mtb',    'Maxxis',      'Crossmark II',           'tubeless'),
    ('mtb',    'Maxxis',      'Pace',                   'tubeless'),
    ('mtb',    'Maxxis',      'Pace II',                'clincher'),
    -- https://www.continental-tires.com/products/bicycle/mtb-tires/
    ('mtb',    'Continental', 'Kryptotal-Fr',           'tubeless'),
    ('mtb',    'Continental', 'Kryptotal-Re',           'tubeless'),
    ('mtb',    'Continental', 'Argotal',                'tubeless'),
    ('mtb',    'Continental', 'Xynotal',                'tubeless'),
    ('mtb',    'Continental', 'Hydrotal',               'tubeless'),
    ('mtb',    'Continental', 'Magnotal',               'tubeless'),
    ('mtb',    'Continental', 'Trinotal',               'tubeless'),
    ('mtb',    'Continental', 'Dubnital',               'tubeless'),
    ('mtb',    'Continental', 'Cross King',             'tubeless'),
    ('mtb',    'Continental', 'Race King',              'tubeless'),
    ('mtb',    'Continental', 'Mountain King',          'tubeless'),
    ('mtb',    'Continental', 'DoubleFighter III',      'clincher'),
    -- https://vittoria.com/collections/cross-country-tires, .../trail-enduro-bike-tires
    ('mtb',    'Vittoria',    'Mezcal',                 'tubeless'),
    ('mtb',    'Vittoria',    'Barzo',                  'tubeless'),
    ('mtb',    'Vittoria',    'Peyote',                 'tubeless'),
    ('mtb',    'Vittoria',    'Saguaro XC',             'tubeless'),
    ('mtb',    'Vittoria',    'Terreno XC',             'tubeless'),
    ('mtb',    'Vittoria',    'Torrente',               'tubeless'),
    ('mtb',    'Vittoria',    'Syerra',                 'tubeless'),
    ('mtb',    'Vittoria',    'Agarro',                 'tubeless'),
    ('mtb',    'Vittoria',    'Mazza',                  'tubeless'),
    ('mtb',    'Vittoria',    'Martello',               'tubeless'),
    ('mtb',    'Vittoria',    'Mostro',                 'tubeless'),
    ('mtb',    'Vittoria',    'Mota',                   'tubeless'),
    -- https://www.michelinman.com/bicycle/browse-tires/by-usage/mtb/enduro
    ('mtb',    'Michelin',    'Wild Enduro MS',         'tubeless'),
    ('mtb',    'Michelin',    'Wild Enduro Rear',       'tubeless'),
    -- https://www.wtb.com/collections/all-tires-updated
    ('mtb',    'WTB',         'Trail Boss',             'tubeless'),
    ('mtb',    'WTB',         'Vigilante',              'tubeless'),
    -- https://www.trekbikes.com/us/en_US/equipment/cycling-components/bike-tires/c/E208/
    ('mtb',    'Bontrager',   'Sainte-Anne',            'tubeless')
) AS tire (category, brand, model, subtype);
