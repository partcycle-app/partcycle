-- Brakes, brake pads, rotors and freehubs: the most common ones for road,
-- gravel and mountain bikes that are sold today, with what their makers say
-- about bleeding, service and wear.

INSERT INTO catalog_brand (name) VALUES
    ('Campagnolo'), ('Chris King'), ('Galfer'), ('Hayes'), ('Hope'),
    ('Industry Nine'), ('Magura'), ('Mavic'), ('SwissStop'), ('Tektro'), ('TRP'),
    ('Zipp')
ON CONFLICT DO NOTHING;

-- Brakes -------------------------------------------------------------------

-- Those SRAM has in the catalog so far are all for mountain bikes.
UPDATE catalog_item SET category = 'mtb' WHERE type = 'brake' AND brand = 'SRAM';

-- An entry is the caliper, which takes the pads. Shimano's have the series in
-- front of the number, where they have one.
INSERT INTO catalog_item (type, category, brand, model, verified)
SELECT 'brake', category, brand, model, true
FROM (VALUES
    -- https://productinfo.shimano.com/pdfs/product/latest/Compatibility_en.pdf (C-461)
    ('road',   'Shimano',    'Dura-Ace BR-R9270'),
    ('road',   'Shimano',    'Ultegra BR-R8170'),
    ('road',   'Shimano',    '105 BR-R7170'),
    ('road',   'Shimano',    'Tiagra BR-4770'),
    ('road',   'Shimano',    'BR-RS305'),
    ('gravel', 'Shimano',    'GRX BR-RX820'),
    ('gravel', 'Shimano',    'GRX BR-RX410'),
    ('mtb',    'Shimano',    'XTR BR-M9200'),
    ('mtb',    'Shimano',    'XTR BR-M9220'),
    ('mtb',    'Shimano',    'XTR BR-M9100'),
    ('mtb',    'Shimano',    'XTR BR-M9120'),
    ('mtb',    'Shimano',    'Deore XT BR-M8200'),
    ('mtb',    'Shimano',    'Deore XT BR-M8220'),
    ('mtb',    'Shimano',    'Deore XT BR-M8100'),
    ('mtb',    'Shimano',    'Deore XT BR-M8120'),
    ('mtb',    'Shimano',    'SLX BR-M7100'),
    ('mtb',    'Shimano',    'SLX BR-M7120'),
    ('mtb',    'Shimano',    'Deore BR-M6200'),
    ('mtb',    'Shimano',    'Deore BR-M6220'),
    ('mtb',    'Shimano',    'Deore BR-M6100'),
    ('mtb',    'Shimano',    'Deore BR-M6120'),
    ('mtb',    'Shimano',    'CUES BR-U8020'),
    ('mtb',    'Shimano',    'BR-MT620'),
    ('mtb',    'Shimano',    'BR-MT600'),
    ('mtb',    'Shimano',    'BR-MT520'),
    ('mtb',    'Shimano',    'BR-MT500'),
    ('mtb',    'Shimano',    'BR-MT420'),
    ('mtb',    'Shimano',    'BR-MT410'),
    ('mtb',    'Shimano',    'BR-MT200'),
    -- https://www.sram.com/globalassets/document-hierarchy/compatibility-map/mtb-and-road-hydraulic-disc-brake-lever-and-caliper-compatibility.pdf
    ('road',   'SRAM',       'RED AXS'),
    ('road',   'SRAM',       'Force AXS'),
    ('road',   'SRAM',       'Rival AXS'),
    ('road',   'SRAM',       'Apex AXS'),
    -- https://www.sram.com/en/sram/mountain/series/level: the last ones for
    -- mountain bikes with DOT fluid. The page of the Code is empty by now.
    ('mtb',    'SRAM',       'Level Bronze Stealth'),
    ('mtb',    'SRAM',       'Level Ultimate Stealth'),
    -- Sold as such: https://www.bikeradar.com/news/campagnolo-record-13-2026
    ('road',   'Campagnolo', 'Super Record 13'),
    ('road',   'Campagnolo', 'Record 13'),
    ('gravel', 'Campagnolo', 'Ekar'),
    -- https://magura.com/brakes/
    ('mtb',    'Magura',     'MT8 SL'),
    ('mtb',    'Magura',     'MT8 Pro'),
    ('mtb',    'Magura',     'MT Sport'),
    ('mtb',    'Magura',     'MT4'),
    ('mtb',    'Magura',     'MT Trail SL'),
    ('mtb',    'Magura',     'MT Trail Sport'),
    ('mtb',    'Magura',     'MT5'),
    ('mtb',    'Magura',     'MT5 Pro'),
    ('mtb',    'Magura',     'MT7 Pro'),
    ('mtb',    'Magura',     'Louise Elite'),
    ('mtb',    'Magura',     'Race Pro'),
    ('mtb',    'Magura',     'Gustav Elite'),
    ('mtb',    'Magura',     'Gustav Pro'),
    -- https://www.hopetech.com/product-documents/brakes,
    -- https://www.hopetech.com/news/the-evo-brake-range
    ('gravel', 'Hope',       'RX4+'),
    ('mtb',    'Hope',       'XCR Pro X2'),
    ('mtb',    'Hope',       'XCR Pro E4'),
    ('mtb',    'Hope',       'Tech 4 X2'),
    ('mtb',    'Hope',       'Tech 4 E4'),
    ('mtb',    'Hope',       'Tech 4 V4'),
    ('mtb',    'Hope',       'EVO X2'),
    ('mtb',    'Hope',       'EVO TR4'),
    ('mtb',    'Hope',       'EVO GR4'),
    ('mtb',    'Hope',       'EVO V6Ti'),
    -- https://eu.trpcycling.com/en-at/collections/brakes
    ('gravel', 'TRP',        'Spyre'),
    ('gravel', 'TRP',        'Spyre SLC'),
    ('gravel', 'TRP',        'HY/RD'),
    ('gravel', 'TRP',        'Hylex'),
    ('gravel', 'TRP',        'Hylex RS'),
    ('mtb',    'TRP',        'DH-R EVO'),
    ('mtb',    'TRP',        'EVO Pro'),
    ('mtb',    'TRP',        'EVO X'),
    ('mtb',    'TRP',        'EVO Expert'),
    ('mtb',    'TRP',        'EVO Comp'),
    ('mtb',    'TRP',        'Trail EVO'),
    ('mtb',    'TRP',        'Slate EVO'),
    -- https://worldwidecyclery.com/collections/brakes/tektro,
    -- https://trekbikes.com/us/en_US/p/599398
    ('mtb',    'Tektro',     'HD-M275'),
    ('mtb',    'Tektro',     'HD-M280'),
    ('mtb',    'Tektro',     'HD-M535'),
    ('mtb',    'Tektro',     'Orion HD-M745'),
    -- https://eu.hayesbicycle.com/collections/disc-brakes
    ('mtb',    'Hayes',      'Dominion A2'),
    ('mtb',    'Hayes',      'Dominion A4')
) AS brake (category, brand, model);

-- SRAM's road brakes and the Level run on DOT fluid: bleed them at least once a
-- year. The other makers give no interval; Magura says its oil does not age.
INSERT INTO catalog_item_interval (catalog_item_id, template, interval_days, source_url)
SELECT id, 'brake_bleed', 365,
       'https://www.sram.com/en/learn/brake-welcome-guide/brake-service-guide'
FROM catalog_item
WHERE type = 'brake' AND brand = 'SRAM' AND (category = 'road' OR model LIKE 'Level %');

-- Pads ---------------------------------------------------------------------

-- Without a category: the same pads fit brakes for the road and for mountain
-- bikes. SRAM sells them by size only, so the model says which brakes they
-- are for. Where a maker does not say what they are made of, the subtype
-- stays empty.
--
-- SRAM (3 mm) and Magura (2.5 mm) give their wear limit with the backing
-- plate, while `pad_thickness` is the friction material alone. Their pads keep
-- the general limit.
INSERT INTO catalog_item (type, subtype, brand, model, mpn, verified)
SELECT 'pads', subtype, brand, model, mpn, true
FROM (VALUES
    -- https://productinfo.shimano.com/pdfs/product/latest/Compatibility_en.pdf (C-192)
    ('organic',       'Shimano',    'L05A-RF',  'BP-L05A-RF'),
    ('sintered',      'Shimano',    'L04C-MF',  'BP-L04C-MF'),
    ('organic',       'Shimano',    'K05S-RX',  'BP-K05S-RX'),
    ('organic',       'Shimano',    'K05Ti-RX', 'BP-K05Ti-RX'),
    ('sintered',      'Shimano',    'K04S-MX',  'BP-K04S-MX'),
    ('sintered',      'Shimano',    'K04Ti-MX', 'BP-K04Ti-MX'),
    ('organic',       'Shimano',    'J05A-RF',  'BP-J05A-RF'),
    ('sintered',      'Shimano',    'J04C-MF',  'BP-J04C-MF'),
    ('organic',       'Shimano',    'G05S-RX',  'BP-G05S-RX'),
    ('organic',       'Shimano',    'G05A-RX',  'BP-G05A-RX'),
    ('sintered',      'Shimano',    'G04S-MX',  'BP-G04S-MX'),
    ('organic',       'Shimano',    'N03A-RF',  'BP-N03A-RF'),
    ('sintered',      'Shimano',    'N04C-MF',  'BP-N04C-MF'),
    ('organic',       'Shimano',    'P03A-RF',  'BP-P03A-RF'),
    ('sintered',      'Shimano',    'P04C-MF',  'BP-P04C-MF'),
    ('organic',       'Shimano',    'D03S-RX',  'BP-D03S-RX'),
    ('sintered',      'Shimano',    'D02S-MX',  'BP-D02S-MX'),
    ('organic',       'Shimano',    'B05S-RX',  'BP-B05S-RX'),
    -- https://www.sram.com/globalassets/document-hierarchy/compatibility-map/sram-avid-disc-brake-pad-identification-guide.pdf
    ('organic',       'SRAM',       'Road / Level 2-piston, organic',           '00.5318.024.001'),
    ('organic',       'SRAM',       'Road / Level 2-piston, powerful organic',  '00.5315.035.031'),
    ('sintered',      'SRAM',       'Road / Level 2-piston, sintered',          '00.5315.035.010'),
    ('organic',       'SRAM',       'G2 / Guide / Level 4-piston, organic',          '00.5318.003.004'),
    ('organic',       'SRAM',       'G2 / Guide / Level 4-piston, powerful organic', '00.5318.003.006'),
    ('sintered',      'SRAM',       'G2 / Guide / Level 4-piston, sintered',         '00.5318.003.005'),
    ('organic',       'SRAM',       'DB / Motive / Code, organic',              '00.5315.023.030'),
    ('sintered',      'SRAM',       'DB / Motive / Code, sintered',             '00.5315.023.010'),
    ('organic',       'SRAM',       'Maven, organic',                           '00.5315.023.031'),
    ('sintered',      'SRAM',       'Maven, sintered',                          '00.5315.023.032'),
    -- https://www.sigmasports.com/products/disc-brake-pads-qonc
    ('organic',       'Campagnolo', 'DB-310',   'DB-310'),
    -- https://magura.com/spare-parts/disc-brake-pads/: all of them are organic
    ('organic',       'Magura',     'MDP 7',    NULL),
    ('organic',       'Magura',     'MDP 8',    NULL),
    ('organic',       'Magura',     'MDP 9',    NULL),
    ('organic',       'Magura',     'MDP 13',   NULL),
    -- https://www.hopetech.com/webtop/modules/_repository/1/documents/hope_brake_pad_guide_20261.pdf
    -- Each in several compounds.
    (NULL,            'Hope',       'X2',               'HBSP237'),
    (NULL,            'Hope',       'E4 / RX4+',        'HBSP323'),
    (NULL,            'Hope',       'V4 / TR4 / GR4',   'HBSP303'),
    (NULL,            'Hope',       'V6',               'HBSP376'),
    -- https://eu.trpcycling.com/en-at/collections/pads
    ('organic',       'TRP',        '4-Piston Performance Resin', NULL),
    ('semi_metallic', 'TRP',        '4-Piston Semi-Metallic',     NULL),
    ('sintered',      'TRP',        '4-Piston Sintered Metallic', NULL),
    ('organic',       'TRP',        '2-Piston Resin',             NULL),
    ('semi_metallic', 'TRP',        '2-Piston Semi-Metallic',     NULL),
    ('organic',       'TRP',        'Hylex RS Performance Resin', NULL),
    ('semi_metallic', 'TRP',        'Hylex RS Semi-Metallic',     NULL),
    ('sintered',      'TRP',        'Hylex RS Sintered Metallic', NULL),
    -- https://hayes.hayesbicycle.com/en-us/product-collections/dominion-brake-pads/
    ('sintered',      'Hayes',      'Dominion A2 T100', NULL),
    ('semi_metallic', 'Hayes',      'Dominion A2 T106', NULL),
    ('sintered',      'Hayes',      'Dominion A4 T100', NULL),
    ('semi_metallic', 'Hayes',      'Dominion A4 T106', NULL),
    -- https://galfer.com/bike/brake-pad-comparison/: a compound for the
    -- brakes of every maker.
    (NULL,            'Galfer',     'Performance G1053', NULL),
    (NULL,            'Galfer',     'Advanced G1851',    NULL),
    (NULL,            'Galfer',     'Pro G1554T',        NULL),
    (NULL,            'Galfer',     'Road G1455',        NULL),
    (NULL,            'Galfer',     'E-Bikes G1652',     NULL),
    -- https://www.swissstop.com/brakepads/discbrakes/: compounds as well, each
    -- in the shapes of most brakes.
    ('organic',       'SwissStop',  'Disc RS',           NULL),
    ('organic',       'SwissStop',  'Disc E',            NULL),
    (NULL,            'SwissStop',  'Disc C',            NULL),
    (NULL,            'SwissStop',  'EXOTherm2',         NULL)
) AS pads (subtype, brand, model, mpn);

-- Rotors -------------------------------------------------------------------

-- As for tires, an entry has no size. `worn` is the maker's limit in mm where
-- there is one for the model; Shimano's for all its rotors is in
-- brand_wear_limit. The subtype is only there where the maker names it.
CREATE TEMPORARY TABLE rotor_seed (
    brand text, model text, subtype text, mounts text[], worn numeric, source_url text
) ON COMMIT DROP;

INSERT INTO rotor_seed (brand, model, subtype, mounts, worn, source_url) VALUES
    -- Mounts: https://worldwidecyclery.com/collections/disc-brake-rotors/shimano,
    -- https://www.bike24.com/cycling/parts/bike-brakes/disc-brakes/f.brand.shimano
    ('Shimano', 'RT-CL900', NULL, '{center_lock}', NULL, NULL),
    ('Shimano', 'RT-CL800', NULL, '{center_lock}', NULL, NULL),
    ('Shimano', 'RT-CL750', NULL, '{center_lock}', NULL, NULL),
    ('Shimano', 'RT-CL700', NULL, '{center_lock}', NULL, NULL),
    ('Shimano', 'RT-MT900', NULL, '{center_lock}', NULL, NULL),
    ('Shimano', 'RT-MT800', NULL, '{center_lock}', NULL, NULL),
    ('Shimano', 'RT-EM300', NULL, '{center_lock}', NULL, NULL),
    ('Shimano', 'SM-RT64',  NULL, '{center_lock}', NULL, NULL),
    ('Shimano', 'SM-RT54',  NULL, '{center_lock}', NULL, NULL),
    ('Shimano', 'RT-MT905', NULL, '{six_bolt}',    NULL, NULL),
    ('Shimano', 'RT-6B750', NULL, '{six_bolt}',    NULL, NULL),
    ('Shimano', 'SM-RT86',  NULL, '{six_bolt}',    NULL, NULL),
    ('Shimano', 'SM-RT66',  NULL, '{six_bolt}',    NULL, NULL),
    ('Shimano', 'SM-RT56',  NULL, '{six_bolt}',    NULL, NULL),
    -- https://www.sram.com/en/service/articles/SRAM-Brake-Rotor-Overview
    -- "CenterLine, CenterLine X, Paceline, Paceline X, or any 1.85 mm rotor"
    -- below 1.55 mm, 2 mm ones (HS2) below 1.7 mm. Some CenterLine for six
    -- bolts are 2 mm as well, but SRAM names the model with the thin ones.
    ('SRAM', 'Paceline',      NULL,        '{six_bolt,center_lock}', 1.55,
     'https://www.sram.com/en/learn/brake-welcome-guide/brake-service-guide'),
    ('SRAM', 'Paceline X',    NULL,        '{center_lock}',          1.55,
     'https://www.sram.com/en/learn/brake-welcome-guide/brake-service-guide'),
    ('SRAM', 'CenterLine',    NULL,        '{six_bolt,center_lock}', 1.55,
     'https://www.sram.com/en/learn/brake-welcome-guide/brake-service-guide'),
    ('SRAM', 'CenterLine X',  'two_piece', '{}',                     1.55,
     'https://www.sram.com/en/learn/brake-welcome-guide/brake-service-guide'),
    ('SRAM', 'CenterLine XR', NULL,        '{six_bolt,center_lock}', 1.55,
     'https://www.sram.com/en/learn/brake-welcome-guide/brake-service-guide'),
    ('SRAM', 'HS2',           NULL,        '{six_bolt,center_lock}', 1.7,
     'https://www.sram.com/en/learn/brake-welcome-guide/brake-service-guide'),
    ('Magura', 'Storm HC',   NULL,        '{six_bolt}',             1.8,
     'https://magura.com/product/storm-hc/'),
    ('Magura', 'Storm SL.2', NULL,        '{six_bolt}',             1.8,
     'https://magura.com/product/storm-sl-2/'),
    ('Magura', 'MDR-C',      NULL,        '{six_bolt,center_lock}', 1.8,
     'https://magura.com/product/mdr-c/'),
    ('Magura', 'MDR-P',      'two_piece', '{six_bolt,center_lock}', 1.8,
     'https://magura.com/product/mdr-p/'),
    ('Magura', 'MDR-S 2.0',  NULL,        '{six_bolt,center_lock}', 1.8,
     'https://magura.com/product/mdr-s-2-0/'),
    ('Magura', 'MDR-S 2.5',  NULL,        '{six_bolt}',             2.1,
     'https://magura.com/product/mdr-s-2-5/'),
    ('Hope', 'Fixed',         'one_piece', '{six_bolt}',             1.5,
     'https://www.hopetech.com/_repository/1/documents/Rotor_Tech_Book_2023(1).pdf'),
    ('Hope', 'Floating',      'two_piece', '{six_bolt,center_lock}', 1.5,
     'https://www.hopetech.com/_repository/1/documents/Rotor_Tech_Book_2023(1).pdf'),
    ('Hope', 'Floating Road', 'two_piece', '{six_bolt,center_lock}', 1.5,
     'https://www.hopetech.com/_repository/1/documents/Rotor_Tech_Book_2023(1).pdf'),
    ('Hope', 'Vented',        'two_piece', '{six_bolt}',             2.9,
     'https://www.hopetech.com/_repository/1/documents/Rotor_Tech_Book_2023(1).pdf'),
    -- 1.8 mm rotors down to 1.5 mm, 2.3 mm ones down to 1.8 mm.
    -- Thickness: https://trpcycling.com/collections/trail-brakes
    ('TRP', 'RS01E', NULL,        '{six_bolt}',    1.8,
     'https://cdn.shopify.com/s/files/1/0840/7783/8623/files/Tektro-TRP-Rotors-Owners-Manual.pdf'),
    ('TRP', 'RS05E', NULL,        '{six_bolt}',    1.8,
     'https://cdn.shopify.com/s/files/1/0840/7783/8623/files/Tektro-TRP-Rotors-Owners-Manual.pdf'),
    ('TRP', 'RS06E', NULL,        '{six_bolt}',    1.8,
     'https://cdn.shopify.com/s/files/1/0840/7783/8623/files/Tektro-TRP-Rotors-Owners-Manual.pdf'),
    ('TRP', 'RC04E', NULL,        '{center_lock}', 1.8,
     'https://cdn.shopify.com/s/files/1/0840/7783/8623/files/Tektro-TRP-Rotors-Owners-Manual.pdf'),
    ('TRP', 'RS02M', NULL,        '{}',            1.5,
     'https://cdn.shopify.com/s/files/1/0840/7783/8623/files/Tektro-TRP-Rotors-Owners-Manual.pdf'),
    ('TRP', 'TR-25', 'two_piece', '{center_lock}', 1.5,
     'https://cdn.shopify.com/s/files/1/0840/7783/8623/files/Tektro-TRP-Rotors-Owners-Manual.pdf'),
    ('TRP', 'TR-33', 'two_piece', '{six_bolt}',    1.5,
     'https://cdn.shopify.com/s/files/1/0840/7783/8623/files/Tektro-TRP-Rotors-Owners-Manual.pdf'),
    ('Campagnolo', '03 AFS', 'two_piece', '{center_lock}', 1.65,
     'https://support.campagnolo.com/media/files/035_2362_Technical%20Manual%20-%20Disc_Brake%20-%20Campagnolo_Rev04_05_2022_ENG.pdf'),
    -- https://galfer.com/bike/products/brake-discs/, thickness and pieces:
    -- https://worldwidecyclery.com/collections/galfer
    -- 1.8 mm rotors down to 1.3 mm, 2 mm ones down to 1.5 mm. The Disc Wave
    -- comes in both, so it keeps the general limit.
    ('Galfer', 'Disc Wave',          'one_piece', '{six_bolt,center_lock}', NULL, NULL),
    ('Galfer', 'Floating Disc Wave', 'two_piece', '{six_bolt}',             1.5,
     'https://galfer.com/bike/tips-bicycle-brake-disc-maintenance/'),
    ('Galfer', 'Disc Shark',         'one_piece', '{six_bolt,center_lock}', 1.5,
     'https://galfer.com/bike/tips-bicycle-brake-disc-maintenance/'),
    ('Galfer', 'Disc Shark EVO',     'two_piece', '{six_bolt,center_lock}', 1.5,
     'https://galfer.com/bike/tips-bicycle-brake-disc-maintenance/'),
    ('Galfer', 'Disc Shark Road',    'two_piece', '{center_lock}',          1.3,
     'https://galfer.com/bike/tips-bicycle-brake-disc-maintenance/');

INSERT INTO catalog_item (type, subtype, brand, model, verified)
SELECT 'rotor', subtype, brand, model, true FROM rotor_seed;

INSERT INTO catalog_item_interface (catalog_item_id, kind, standard)
SELECT i.id, 'rotor_mount', mount
FROM rotor_seed s
JOIN catalog_item i ON i.type = 'rotor' AND i.brand = s.brand AND i.model = s.model
CROSS JOIN LATERAL unnest(s.mounts) AS mount;

INSERT INTO catalog_item_wear_limit (catalog_item_id, kind, threshold, source_url)
SELECT i.id, 'rotor_thickness', s.worn, s.source_url
FROM rotor_seed s
JOIN catalog_item i ON i.type = 'rotor' AND i.brand = s.brand AND i.model = s.model
WHERE s.worn IS NOT NULL;

-- Freehubs -----------------------------------------------------------------

-- An entry is the drive system of a hub. Each comes with bodies for several
-- cassettes: `bodies` has those we found on sale.
CREATE TEMPORARY TABLE freehub_seed (
    brand text, model text, subtype text, bodies text[], days integer, source_url text
) ON COMMIT DROP;

INSERT INTO freehub_seed (brand, model, subtype, bodies, days, source_url) VALUES
    -- https://www.dtswiss.com/en/wheels/ratchet-overview,
    -- https://www.bike24.com/cycling/parts/bike-hubs/freehubs/f.brand.dt-swiss
    -- Serviced every 6 months, as DT Swiss says for all its freehubs
    -- (service_rule_template_interval); only for Ratchet EXP it says yearly.
    ('DT Swiss', 'Ratchet',     'ratchet', '{hg,hg_road_11,microspline,xd,xdr,n3w}', NULL, NULL),
    ('DT Swiss', 'Ratchet EXP', 'ratchet', '{hg_road_11,microspline,xd,xdr,n3w}',    365,
     'https://dtswiss.com/en/ratchet-exp-maintenance-notice'),
    ('DT Swiss', 'Ratchet LN',  'ratchet', '{hg,hg_road_11,microspline,xd,xdr}',     NULL, NULL),
    ('DT Swiss', 'Ratchet DEG', 'ratchet', '{hg,microspline,xd}',                    NULL, NULL),
    ('DT Swiss', '3-Pawl',      'pawl',    '{hg,microspline,xdr}',                   NULL, NULL),
    -- https://bikerumor.com/hope-pro-5-hubs-pick-up-faster-with-108-poes-reduced-drag
    ('Hope', 'Pro 5', 'pawl', '{hg,microspline,xd,n3w}', NULL, NULL),
    -- https://industrynine.com/documents/hydra2-service-guide.pdf
    ('Industry Nine', 'Hydra2', 'pawl', '{hg,microspline,xd}', NULL, NULL),
    -- "Every 6-12 months in normal and dry conditions". Bodies:
    -- https://chrisking.com/products/twin-bearing-driveshell-conversions,
    -- https://chrisking.com/products/r45d-gen-4-conversion-kits
    ('Chris King', 'RingDrive', 'ratchet', '{hg,hg_road_11,microspline,xd,xdr}', 180,
     'https://chrisking.com/pages/boost-cl-manual'),
    -- https://www.mavic.com/en-int/p/mr801-infinity-sp-disc-rr1342,
    -- https://www.mavic.com/es-es/p/freewheel-body-xd-xdr-oc2703
    ('Mavic', 'Instant Drive 360', 'ratchet', '{hg_road_11,microspline,xd,xdr,n3w}', NULL, NULL),
    -- "Once per year ... lubricate the pawls". Bodies of the ZR1 SL:
    -- https://support.zipp.com/hc/en-us/articles/36306911415195
    ('Zipp', 'ZR1',    'pawl', '{}', 365,
     'https://www.sram.com/globalassets/document-hierarchy/service-manuals/zipp/wheels-and-hubs/service-manual-zr1-and-zr1-sl-hubs-english.pdf'),
    ('Zipp', 'ZR1 SL', 'pawl', '{hg_road_11,microspline,xdr,n3w}', 365,
     'https://www.sram.com/globalassets/document-hierarchy/service-manuals/zipp/wheels-and-hubs/service-manual-zr1-and-zr1-sl-hubs-english.pdf');

INSERT INTO catalog_item (type, subtype, brand, model, verified)
SELECT 'freehub', subtype, brand, model, true FROM freehub_seed;

INSERT INTO catalog_item_interface (catalog_item_id, kind, standard)
SELECT i.id, 'freehub_body', body
FROM freehub_seed s
JOIN catalog_item i ON i.type = 'freehub' AND i.brand = s.brand AND i.model = s.model
CROSS JOIN LATERAL unnest(s.bodies) AS body;

INSERT INTO catalog_item_interval (catalog_item_id, template, interval_days, source_url)
SELECT i.id, 'freehub_service', s.days, s.source_url
FROM freehub_seed s
JOIN catalog_item i ON i.type = 'freehub' AND i.brand = s.brand AND i.model = s.model
WHERE s.days IS NOT NULL;
