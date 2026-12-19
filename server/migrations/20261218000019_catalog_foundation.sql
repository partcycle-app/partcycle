-- Catalog foundation: subtypes, manufacturer part numbers, interface
-- standards and default service intervals per catalog entry, plus generic
-- entries ("Generic 6902 cartridge bearing") for parts whose exact model the
-- user does not know.
--
-- Interface standards are the groundwork for a compatibility check later
-- (a 6902 bearing fits a hub that takes 6902 bearings). Nothing checks them
-- yet.

-- Finer kinds within a catalog type, e.g. cartridge vs cup-and-cone bearings.
CREATE TABLE catalog_subtype (
    catalog_type  text    NOT NULL REFERENCES catalog_type (key),
    key           text    NOT NULL CHECK (key ~ '^[a-z][a-z0-9_]*$'),
    -- Display order within the type.
    position      integer NOT NULL,

    PRIMARY KEY (catalog_type, key)
);

INSERT INTO catalog_subtype (catalog_type, key, position) VALUES
    ('bearing',        'cartridge',        1),
    ('bearing',        'angular_contact',  2),
    ('bearing',        'cup_and_cone',     3),
    ('tire',           'tubeless',         1),
    ('tire',           'clincher',         2),
    ('tire',           'tubular',          3),
    ('pads',           'organic',          1),
    ('pads',           'sintered',         2),
    ('pads',           'semi_metallic',    3),
    ('rotor',          'one_piece',        1),
    ('rotor',          'two_piece',        2),
    ('freehub',        'pawl',             1),
    ('freehub',        'ratchet',          2),
    ('bottom_bracket', 'threaded',         1),
    ('bottom_bracket', 'press_fit',        2),
    ('lubricant',      'hot_wax',          1),
    ('lubricant',      'drip_wax',         2),
    ('lubricant',      'dry',              3),
    ('lubricant',      'wet',              4);

ALTER TABLE catalog_item
    ADD COLUMN subtype text,
    -- Manufacturer part number, e.g. "CN-M8100" or "ICNM8100116Q".
    ADD COLUMN mpn     text CHECK (btrim(mpn) <> ''),
    -- A stand-in for any part of this kind ("Generic 6902 cartridge bearing"),
    -- not a product of one maker.
    ADD COLUMN generic boolean NOT NULL DEFAULT false,
    ADD CONSTRAINT catalog_item_subtype_fkey
        FOREIGN KEY (type, subtype) REFERENCES catalog_subtype (catalog_type, key);

CREATE UNIQUE INDEX catalog_item_brand_mpn_key
    ON catalog_item (lower(brand), lower(mpn)) WHERE mpn IS NOT NULL;

-- A kind of interface between two parts, e.g. the bearing size or the
-- freehub body.
CREATE TABLE interface_kind (
    key       text    PRIMARY KEY CHECK (key ~ '^[a-z][a-z0-9_]*$'),
    position  integer NOT NULL
);

-- The values an interface can take, e.g. bearing size 6902 or axle 12x142.
CREATE TABLE interface_standard (
    kind      text    NOT NULL REFERENCES interface_kind (key),
    key       text    NOT NULL CHECK (key ~ '^[a-z0-9][a-z0-9_.]*$'),
    -- Human readable name, e.g. "12 × 142 mm thru axle".
    label     text    NOT NULL CHECK (btrim(label) <> ''),
    position  integer NOT NULL,

    PRIMARY KEY (kind, key)
);

INSERT INTO interface_kind (key, position) VALUES
    ('bearing_size',   1),
    ('axle',           2),
    ('wheel_size',     3),
    ('freehub_body',   4),
    ('chain_speed',    5),
    ('rotor_mount',    6),
    ('rotor_size',     7),
    ('bb_shell',       8),
    ('headset_upper',  9),
    ('headset_lower', 10);

INSERT INTO interface_standard (kind, key, label, position) VALUES
    -- ISO designations of radial ball bearings: bore × outer × width in mm.
    ('bearing_size', '608',   '608 (8 × 22 × 7)',     1),
    ('bearing_size', '6000',  '6000 (10 × 26 × 8)',   2),
    ('bearing_size', '6001',  '6001 (12 × 28 × 8)',   3),
    ('bearing_size', '6800',  '6800 (10 × 19 × 5)',   4),
    ('bearing_size', '6801',  '6801 (12 × 21 × 5)',   5),
    ('bearing_size', '6802',  '6802 (15 × 24 × 5)',   6),
    ('bearing_size', '6803',  '6803 (17 × 26 × 5)',   7),
    ('bearing_size', '6804',  '6804 (20 × 32 × 7)',   8),
    ('bearing_size', '6805',  '6805 (25 × 37 × 7)',   9),
    ('bearing_size', '6806',  '6806 (30 × 42 × 7)',  10),
    ('bearing_size', '6900',  '6900 (10 × 22 × 6)',  11),
    ('bearing_size', '6901',  '6901 (12 × 24 × 6)',  12),
    ('bearing_size', '6902',  '6902 (15 × 28 × 7)',  13),
    ('bearing_size', '6903',  '6903 (17 × 30 × 7)',  14),

    ('axle', 'qr_9x100',  '9 × 100 mm quick release',   1),
    ('axle', 'qr_10x130', '10 × 130 mm quick release',  2),
    ('axle', 'qr_10x135', '10 × 135 mm quick release',  3),
    ('axle', '12x100',    '12 × 100 mm thru axle',      4),
    ('axle', '15x100',    '15 × 100 mm thru axle',      5),
    ('axle', '15x110',    '15 × 110 mm thru axle (Boost)', 6),
    ('axle', '12x142',    '12 × 142 mm thru axle',      7),
    ('axle', '12x148',    '12 × 148 mm thru axle (Boost)', 8),
    ('axle', '12x157',    '12 × 157 mm thru axle',      9),

    -- ETRTO bead seat diameter.
    ('wheel_size', '622', '622 mm (700C / 29")',   1),
    ('wheel_size', '584', '584 mm (650B / 27.5")', 2),
    ('wheel_size', '559', '559 mm (26")',          3),

    ('freehub_body', 'hg',          'Shimano HG',            1),
    ('freehub_body', 'hg_road_11',  'Shimano HG 11-speed road', 2),
    ('freehub_body', 'microspline', 'Shimano Micro Spline',  3),
    ('freehub_body', 'xd',          'SRAM XD',               4),
    ('freehub_body', 'xdr',         'SRAM XDR',              5),
    ('freehub_body', 'n3w',         'Campagnolo N3W',        6),

    ('chain_speed', '9',  '9-speed',  1),
    ('chain_speed', '10', '10-speed', 2),
    ('chain_speed', '11', '11-speed', 3),
    ('chain_speed', '12', '12-speed', 4),
    ('chain_speed', '13', '13-speed', 5),

    ('rotor_mount', 'six_bolt',    '6-bolt',      1),
    ('rotor_mount', 'center_lock', 'Center Lock', 2),

    ('rotor_size', '140', '140 mm', 1),
    ('rotor_size', '160', '160 mm', 2),
    ('rotor_size', '180', '180 mm', 3),
    ('rotor_size', '203', '203 mm', 4),
    ('rotor_size', '220', '220 mm', 5),

    ('bb_shell', 'bsa',      'BSA (English threaded, 68/73 mm)', 1),
    ('bb_shell', 'ita',      'Italian threaded',                 2),
    ('bb_shell', 't47',      'T47 threaded',                     3),
    ('bb_shell', 'bb86',     'BB86 / BB92 press fit (41 mm)',    4),
    ('bb_shell', 'bb30',     'BB30 (42 mm, bearings in frame)',  5),
    ('bb_shell', 'pf30',     'PF30 press fit (46 mm)',           6),
    ('bb_shell', 'bb386evo', 'BB386EVO press fit (46 mm)',       7),

    -- Standardized Headset Identification System: type, cup bore / steerer.
    ('headset_upper', 'zs44_28.6', 'ZS44/28.6', 1),
    ('headset_upper', 'zs56_28.6', 'ZS56/28.6', 2),
    ('headset_upper', 'is41_28.6', 'IS41/28.6', 3),
    ('headset_upper', 'is42_28.6', 'IS42/28.6', 4),
    ('headset_upper', 'ec34_28.6', 'EC34/28.6', 5),
    ('headset_upper', 'ec44_28.6', 'EC44/28.6', 6),
    ('headset_lower', 'zs44_30',   'ZS44/30',   1),
    ('headset_lower', 'zs56_40',   'ZS56/40',   2),
    ('headset_lower', 'is42_30',   'IS42/30',   3),
    ('headset_lower', 'is52_40',   'IS52/40',   4),
    ('headset_lower', 'ec34_30',   'EC34/30',   5),
    ('headset_lower', 'ec44_40',   'EC44/40',   6),
    ('headset_lower', 'ec56_40',   'EC56/40',   7);

-- Which interfaces must match for a part to fit a slot: the parent offers a
-- standard for the slot, the child has one of its own.
ALTER TABLE slot ADD COLUMN interface_kinds text[] NOT NULL DEFAULT '{}';

UPDATE slot SET interface_kinds = CASE
    WHEN parent_type = 'bike' AND key IN ('front_wheel', 'rear_wheel') THEN '{axle,wheel_size}'
    WHEN parent_type = 'bike' AND key = 'chain'          THEN '{chain_speed}'
    WHEN parent_type = 'bike' AND key = 'bottom_bracket' THEN '{bb_shell}'
    WHEN parent_type = 'bike' AND key = 'headset'        THEN '{headset_upper,headset_lower}'
    WHEN key = 'tire'                                     THEN '{wheel_size}'
    WHEN key = 'rotor'                                    THEN '{rotor_mount}'
    WHEN key IN ('bearing_left', 'bearing_right')         THEN '{bearing_size}'
    WHEN key = 'cassette'                                 THEN '{freehub_body}'
    ELSE '{}'
END::text[];

-- Interfaces of a catalog entry. With slot NULL the standard is the part's
-- own (this bearing is a 6902); with a slot it is what the part offers there
-- (this hub takes 6902 bearings in bearing_left). Several rows of one kind
-- mean "any of these".
CREATE TABLE catalog_item_interface (
    catalog_item_id  uuid NOT NULL REFERENCES catalog_item (id) ON DELETE CASCADE,
    -- A slot of the entry's component type; checked by the application.
    slot             text CHECK (slot ~ '^[a-z][a-z0-9_]*$'),
    kind             text NOT NULL,
    standard         text NOT NULL,

    FOREIGN KEY (kind, standard) REFERENCES interface_standard (kind, key),
    CONSTRAINT catalog_item_interface_key
        UNIQUE NULLS NOT DISTINCT (catalog_item_id, slot, kind, standard)
);

CREATE INDEX catalog_item_interface_standard_idx
    ON catalog_item_interface (kind, standard) WHERE slot IS NULL;

-- Initial catalog entries: common chains and chain lubricants. Kept small
-- on purpose; users can suggest more later. A chain's speed is its
-- chain_speed interface, a lubricant's form its subtype.
CREATE TEMPORARY TABLE chain_seed (brand text, model text, speeds text) ON COMMIT DROP;

INSERT INTO chain_seed (brand, model, speeds) VALUES
    ('Shimano', 'CN-HG54',       '10'),
    ('Shimano', 'CN-HG95',       '10'),
    ('Shimano', 'CN-HG601',      '11'),
    ('Shimano', 'CN-HG701',      '11'),
    ('Shimano', 'CN-HG901',      '11'),
    ('Shimano', 'CN-M6100',      '12'),
    ('Shimano', 'CN-M8100',      '12'),
    ('Shimano', 'CN-M9100',      '12'),
    ('SRAM',    'PC-1110',       '11'),
    ('SRAM',    'PC-1130',       '11'),
    ('SRAM',    'PC-1170',       '11'),
    ('SRAM',    'NX Eagle',      '12'),
    ('SRAM',    'GX Eagle',      '12'),
    ('SRAM',    'X01 Eagle',     '12'),
    ('SRAM',    'XX1 Eagle',     '12'),
    ('SRAM',    'Rival Flattop', '12'),
    ('SRAM',    'Force Flattop', '12'),
    ('SRAM',    'Red Flattop',   '12'),
    ('KMC',     'X10',           '10'),
    ('KMC',     'X11',           '11'),
    ('KMC',     'X12',           '12'),
    ('YBN',     'SLA-H11',       '11');

INSERT INTO catalog_item (type, brand, model, verified)
SELECT 'chain', brand, model, true FROM chain_seed;

INSERT INTO catalog_item_interface (catalog_item_id, kind, standard)
SELECT i.id, 'chain_speed', s.speeds
FROM chain_seed s
JOIN catalog_item i ON i.type = 'chain' AND i.brand = s.brand AND i.model = s.model;

INSERT INTO catalog_item (type, subtype, brand, model, verified) VALUES
    ('lubricant', 'hot_wax',  'Silca',            'Secret Chain Blend',         true),
    ('lubricant', 'drip_wax', 'Silca',            'Super Secret Chain Coating', true),
    ('lubricant', 'hot_wax',  'Molten Speed Wax', 'Molten Speed Wax',           true),
    ('lubricant', 'drip_wax', 'CeramicSpeed',     'UFO Drip All Conditions',    true),
    ('lubricant', 'drip_wax', 'CeramicSpeed',     'UFO Drip Wet Conditions',    true),
    ('lubricant', 'hot_wax',  'CeramicSpeed',     'UFO Speed Wax',              true),
    ('lubricant', 'hot_wax',  'CeramicSpeed',     'UFO Wax Ultra Endurance',    true),
    ('lubricant', 'hot_wax',  'Cyclowax',         'Basic Wax',                  true),
    ('lubricant', 'hot_wax',  'Cyclowax',         'Performance Wax',            true),
    ('lubricant', 'hot_wax',  'Cyclowax',         'Race Wax',                   true),
    ('lubricant', 'drip_wax', 'Optimize',         'Chain Wax',                  true),
    ('lubricant', 'drip_wax', 'Optimize',         'Graphite Chain Wax',         true),
    ('lubricant', 'drip_wax', 'Optimize',         'Graphene Chain Wax',         true),
    ('lubricant', 'hot_wax',  'Optimize',         'Graphite Hot Wax',           true),
    ('lubricant', 'hot_wax',  'Optimize',         'Graphene Hot Wax',           true),
    ('lubricant', 'drip_wax', 'Squirt',           'Long Lasting Dry Lube',      true),
    ('lubricant', 'dry',      'Rock N Roll',      'Gold',                       true),
    ('lubricant', 'dry',      'Finish Line',      'Dry',                        true),
    ('lubricant', 'wet',      'Finish Line',      'Wet',                        true),
    ('lubricant', 'dry',      'Muc-Off',          'Dry Lube',                   true),
    ('lubricant', 'wet',      'Muc-Off',          'Wet Lube',                   true);

-- Default service intervals of a catalog entry from its maker's guidance.
-- They replace the template's intervals when a rule is created from the
-- template for a component of this model, or for a component last serviced
-- with this product (a lubricant's interval for chain_wax).
CREATE TABLE catalog_item_interval (
    catalog_item_id       uuid    NOT NULL REFERENCES catalog_item (id) ON DELETE CASCADE,
    template              text    NOT NULL REFERENCES service_rule_template (key),
    interval_distance     bigint  CHECK (interval_distance > 0),     -- metres
    interval_moving_time  integer CHECK (interval_moving_time > 0),  -- seconds
    interval_days         integer CHECK (interval_days > 0),
    source_url            text    NOT NULL,

    PRIMARY KEY (catalog_item_id, template),
    CONSTRAINT catalog_item_interval_has_interval CHECK (
        num_nonnulls(interval_distance, interval_moving_time, interval_days) > 0
    )
);

-- Wheel and hub maintenance. Wheels wear by riding, not by standing in the
-- garage, so these count distance only (Markus, 2026-12-19).
INSERT INTO service_rule_template
    (key, component_type, kind, interval_distance, interval_days, source_url, position)
VALUES
    -- Halo: service wheels every 2,000 miles, including truing and
    -- re-tensioning
    -- (https://halo-usa.helpscoutdocs.com/article/75-how-often-should-i-have-my-wheels-serviced).
    -- DT Swiss (rim manual) gives 6 months; we keep the distance only.
    ('front_wheel_true', 'front_wheel', 'truing', 3200000, NULL,
     'https://halo-usa.helpscoutdocs.com/article/75-how-often-should-i-have-my-wheels-serviced', 1),
    ('rear_wheel_true', 'rear_wheel', 'truing', 3200000, NULL,
     'https://halo-usa.helpscoutdocs.com/article/75-how-often-should-i-have-my-wheels-serviced', 1),
    -- DT Swiss gives 10,000 km for hub bearings (per Markus; their manuals
    -- online only say 12 months for a full hub service and 6 months for the
    -- small service of freewheel body and end caps). The freehub keeps the
    -- same ratio: half the hub interval, 5,000 km.
    ('front_wheel_hub_service', 'front_wheel', 'hub_service', 10000000, NULL,
     'https://nuxx.net/files/bicycle/dtswiss/Spline_Wheels_Technical_Manual_V2022.03.pdf', 2),
    ('rear_wheel_hub_service', 'rear_wheel', 'hub_service', 10000000, NULL,
     'https://nuxx.net/files/bicycle/dtswiss/Spline_Wheels_Technical_Manual_V2022.03.pdf', 2),
    ('freehub_service', 'freehub', 'freehub_service', 5000000, NULL,
     'https://nuxx.net/files/bicycle/dtswiss/Spline_Wheels_Technical_Manual_V2022.03.pdf', 1);

-- CeramicSpeed: one application lasts 300 km in dry, clean conditions.
INSERT INTO catalog_item_interval (catalog_item_id, template, interval_distance, source_url)
SELECT id, 'chain_wax', 300000, 'https://www.ceramicspeed.com/products/ufo-ultimate-care-bundle'
FROM catalog_item
WHERE brand = 'CeramicSpeed' AND model = 'UFO Drip All Conditions';

-- Generic entries. Their brand is "Generic"; the subtype and interfaces say
-- what kind of part they stand for.
CREATE TEMPORARY TABLE generic_seed (
    type      text,
    subtype   text,
    model     text,
    specs     jsonb,
    -- {kind: standard} of the part's own interfaces.
    own       jsonb
) ON COMMIT DROP;

INSERT INTO generic_seed (type, subtype, model, specs, own) VALUES
    ('bearing', 'cartridge', '608 cartridge bearing',  '{"bore_mm": 8,  "outer_mm": 22, "width_mm": 7}', '{"bearing_size": "608"}'),
    ('bearing', 'cartridge', '6000 cartridge bearing', '{"bore_mm": 10, "outer_mm": 26, "width_mm": 8}', '{"bearing_size": "6000"}'),
    ('bearing', 'cartridge', '6001 cartridge bearing', '{"bore_mm": 12, "outer_mm": 28, "width_mm": 8}', '{"bearing_size": "6001"}'),
    ('bearing', 'cartridge', '6800 cartridge bearing', '{"bore_mm": 10, "outer_mm": 19, "width_mm": 5}', '{"bearing_size": "6800"}'),
    ('bearing', 'cartridge', '6801 cartridge bearing', '{"bore_mm": 12, "outer_mm": 21, "width_mm": 5}', '{"bearing_size": "6801"}'),
    ('bearing', 'cartridge', '6802 cartridge bearing', '{"bore_mm": 15, "outer_mm": 24, "width_mm": 5}', '{"bearing_size": "6802"}'),
    ('bearing', 'cartridge', '6803 cartridge bearing', '{"bore_mm": 17, "outer_mm": 26, "width_mm": 5}', '{"bearing_size": "6803"}'),
    ('bearing', 'cartridge', '6804 cartridge bearing', '{"bore_mm": 20, "outer_mm": 32, "width_mm": 7}', '{"bearing_size": "6804"}'),
    ('bearing', 'cartridge', '6805 cartridge bearing', '{"bore_mm": 25, "outer_mm": 37, "width_mm": 7}', '{"bearing_size": "6805"}'),
    ('bearing', 'cartridge', '6806 cartridge bearing', '{"bore_mm": 30, "outer_mm": 42, "width_mm": 7}', '{"bearing_size": "6806"}'),
    ('bearing', 'cartridge', '6900 cartridge bearing', '{"bore_mm": 10, "outer_mm": 22, "width_mm": 6}', '{"bearing_size": "6900"}'),
    ('bearing', 'cartridge', '6901 cartridge bearing', '{"bore_mm": 12, "outer_mm": 24, "width_mm": 6}', '{"bearing_size": "6901"}'),
    ('bearing', 'cartridge', '6902 cartridge bearing', '{"bore_mm": 15, "outer_mm": 28, "width_mm": 7}', '{"bearing_size": "6902"}'),
    ('bearing', 'cartridge', '6903 cartridge bearing', '{"bore_mm": 17, "outer_mm": 30, "width_mm": 7}', '{"bearing_size": "6903"}'),
    ('bearing', 'cup_and_cone', 'Cup-and-cone bearing, 3/16" balls', '{"ball_diameter_in": "3/16"}', '{}'),
    ('bearing', 'cup_and_cone', 'Cup-and-cone bearing, 1/4" balls',  '{"ball_diameter_in": "1/4"}',  '{}'),

    ('chain', NULL, '9-speed chain',  '{}', '{"chain_speed": "9"}'),
    ('chain', NULL, '10-speed chain', '{}', '{"chain_speed": "10"}'),
    ('chain', NULL, '11-speed chain', '{}', '{"chain_speed": "11"}'),
    ('chain', NULL, '12-speed chain', '{}', '{"chain_speed": "12"}'),

    ('cassette', NULL, '10-speed HG cassette',          '{}', '{"chain_speed": "10", "freehub_body": "hg"}'),
    ('cassette', NULL, '11-speed HG road cassette',     '{}', '{"chain_speed": "11", "freehub_body": "hg_road_11"}'),
    ('cassette', NULL, '11-speed HG cassette',          '{}', '{"chain_speed": "11", "freehub_body": "hg"}'),
    ('cassette', NULL, '12-speed HG cassette',          '{}', '{"chain_speed": "12", "freehub_body": "hg"}'),
    ('cassette', NULL, '12-speed Micro Spline cassette', '{}', '{"chain_speed": "12", "freehub_body": "microspline"}'),
    ('cassette', NULL, '12-speed XD cassette',          '{}', '{"chain_speed": "12", "freehub_body": "xd"}'),
    ('cassette', NULL, '12-speed XDR cassette',         '{}', '{"chain_speed": "12", "freehub_body": "xdr"}'),

    ('freehub', NULL, 'HG freehub body',           '{}', '{"freehub_body": "hg"}'),
    ('freehub', NULL, 'Micro Spline freehub body', '{}', '{"freehub_body": "microspline"}'),
    ('freehub', NULL, 'XD freehub body',           '{}', '{"freehub_body": "xd"}'),
    ('freehub', NULL, 'XDR freehub body',          '{}', '{"freehub_body": "xdr"}'),

    ('tire', 'tubeless', '700C tubeless tire',  '{}', '{"wheel_size": "622"}'),
    ('tire', 'clincher', '700C clincher tire',  '{}', '{"wheel_size": "622"}'),
    ('tire', 'tubeless', '27.5" tubeless tire', '{}', '{"wheel_size": "584"}'),
    ('tire', 'clincher', '27.5" clincher tire', '{}', '{"wheel_size": "584"}'),
    ('tire', 'tubeless', '26" tubeless tire',   '{}', '{"wheel_size": "559"}'),
    ('tire', 'clincher', '26" clincher tire',   '{}', '{"wheel_size": "559"}'),

    ('rotor', 'one_piece', '140 mm 6-bolt rotor',      '{}', '{"rotor_mount": "six_bolt",    "rotor_size": "140"}'),
    ('rotor', 'one_piece', '160 mm 6-bolt rotor',      '{}', '{"rotor_mount": "six_bolt",    "rotor_size": "160"}'),
    ('rotor', 'one_piece', '180 mm 6-bolt rotor',      '{}', '{"rotor_mount": "six_bolt",    "rotor_size": "180"}'),
    ('rotor', 'one_piece', '203 mm 6-bolt rotor',      '{}', '{"rotor_mount": "six_bolt",    "rotor_size": "203"}'),
    ('rotor', 'one_piece', '140 mm Center Lock rotor', '{}', '{"rotor_mount": "center_lock", "rotor_size": "140"}'),
    ('rotor', 'one_piece', '160 mm Center Lock rotor', '{}', '{"rotor_mount": "center_lock", "rotor_size": "160"}'),
    ('rotor', 'one_piece', '180 mm Center Lock rotor', '{}', '{"rotor_mount": "center_lock", "rotor_size": "180"}'),
    ('rotor', 'one_piece', '203 mm Center Lock rotor', '{}', '{"rotor_mount": "center_lock", "rotor_size": "203"}'),

    ('pads', 'organic',  'Organic disc brake pads',  '{}', '{}'),
    ('pads', 'sintered', 'Sintered disc brake pads', '{}', '{}'),

    ('bottom_bracket', 'threaded',  'BSA bottom bracket',  '{}', '{"bb_shell": "bsa"}'),
    ('bottom_bracket', 'threaded',  'T47 bottom bracket',  '{}', '{"bb_shell": "t47"}'),
    ('bottom_bracket', 'press_fit', 'BB86 bottom bracket', '{}', '{"bb_shell": "bb86"}'),
    ('bottom_bracket', 'press_fit', 'PF30 bottom bracket', '{}', '{"bb_shell": "pf30"}');

INSERT INTO catalog_item (type, subtype, brand, model, specs, verified, generic)
SELECT type, subtype, 'Generic', model, specs, true, true FROM generic_seed
ON CONFLICT DO NOTHING;

INSERT INTO catalog_item_interface (catalog_item_id, kind, standard)
SELECT ci.id, own.key, own.value
FROM generic_seed g
JOIN catalog_item ci ON ci.type = g.type AND ci.brand = 'Generic' AND ci.model = g.model
CROSS JOIN LATERAL jsonb_each_text(g.own) AS own
ON CONFLICT DO NOTHING;
