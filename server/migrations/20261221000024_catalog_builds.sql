-- Bike builds in the catalog: a bike type with the parts it comes with, for
-- the setup guide ("Gravel 1x12"). Generic builds stand for a kind of bike;
-- builds of real bikes (maker, model, year, exact parts) can follow.

CREATE TABLE catalog_build (
    id         uuid    PRIMARY KEY DEFAULT uuidv7(),
    name       text    NOT NULL CHECK (btrim(name) <> ''),
    brand      text    NOT NULL CHECK (btrim(brand) <> ''),
    -- Mirrors BikeType (crates/domain/src/part.rs).
    bike_type  text    NOT NULL
        CHECK (bike_type IN ('road', 'gravel', 'hardtail', 'full_suspension')),
    generic    boolean NOT NULL DEFAULT false,
    position   integer NOT NULL DEFAULT 0
);

CREATE UNIQUE INDEX catalog_build_brand_name_key ON catalog_build (lower(brand), lower(name));

-- One part of a build. `path` is the chain of slot keys from the bike, e.g.
-- `fork/front_wheel/tire`; the parent path must be a part of the same
-- build. That the slots exist, take this type and fit the bike type is
-- checked by a test (crates/api/tests/builds.rs), like the slot data itself.
CREATE TABLE catalog_build_part (
    build_id        uuid    NOT NULL REFERENCES catalog_build (id) ON DELETE CASCADE,
    path            text    NOT NULL CHECK (path ~ '^[a-z_]+(/[a-z_]+)*$'),
    component_type  text    NOT NULL REFERENCES component_type (key),
    subtype         text,
    catalog_item_id uuid    REFERENCES catalog_item (id),
    name            text    NOT NULL CHECK (btrim(name) <> ''),
    -- Offered but left out unless the rider picks it (wheel bearings).
    optional        boolean NOT NULL DEFAULT false,
    position        integer NOT NULL,
    PRIMARY KEY (build_id, path),
    FOREIGN KEY (component_type, subtype) REFERENCES catalog_subtype (catalog_type, key)
);

-- The four generic builds, one per bike type. Parts follow the slots; only
-- the chain names a catalog entry, since the drivetrain name says its speed.
-- Cassette, freehub, tires and rotors vary too much between bikes of a
-- kind to guess; the rider picks the model later.
INSERT INTO catalog_build (name, brand, bike_type, generic, position) VALUES
    ('Gravel 1×12',  'Generic', 'gravel',          true, 1),
    ('Road 2×12',    'Generic', 'road',            true, 2),
    ('MTB hardtail', 'Generic', 'hardtail',        true, 3),
    ('MTB full sus', 'Generic', 'full_suspension', true, 4);

CREATE TEMPORARY TABLE generic_build_part (
    path      text,
    type      text,
    name      text,
    optional  boolean,
    position  integer
) ON COMMIT DROP;

INSERT INTO generic_build_part VALUES
    ('chain',                              'chain',          'Chain',                false, 1),
    ('bottom_bracket',                     'bottom_bracket', 'Bottom bracket',       false, 2),
    ('rear_wheel',                         'rear_wheel',     'Rear wheel',           false, 3),
    ('rear_wheel/tire',                    'tire',           'Rear tire',            false, 4),
    ('rear_wheel/cassette',                'cassette',       'Cassette',             false, 5),
    ('rear_wheel/freehub',                 'freehub',        'Freehub',              false, 6),
    ('rear_wheel/rotor',                   'rotor',          'Rear rotor',           false, 7),
    ('rear_wheel/bearing_left',            'bearing',        'Rear bearing, left',   true,  8),
    ('rear_wheel/bearing_right',           'bearing',        'Rear bearing, right',  true,  9),
    ('fork',                               'fork',           'Fork',                 false, 10),
    ('fork/front_wheel',                   'front_wheel',    'Front wheel',          false, 11),
    ('fork/front_wheel/tire',              'tire',           'Front tire',           false, 12),
    ('fork/front_wheel/rotor',             'rotor',          'Front rotor',          false, 13),
    ('fork/front_wheel/bearing_left',      'bearing',        'Front bearing, left',  true,  14),
    ('fork/front_wheel/bearing_right',     'bearing',        'Front bearing, right', true,  15),
    ('pads_front',                         'pads',           'Front brake pads',     false, 16),
    ('pads_rear',                          'pads',           'Rear brake pads',      false, 17),
    ('rear_shock',                         'rear_shock',     'Rear shock',           false, 18),
    ('headset',                            'headset',        'Headset',              false, 19);

INSERT INTO catalog_build_part
    (build_id, path, component_type, subtype, catalog_item_id, name, optional, position)
SELECT b.id, p.path, p.type,
       CASE
           WHEN p.type = 'fork' AND b.bike_type IN ('road', 'gravel') THEN 'rigid'
           WHEN p.type IN ('fork', 'rear_shock') THEN 'air'
       END,
       CASE WHEN p.type = 'chain' THEN (
           SELECT id FROM catalog_item
           WHERE type = 'chain' AND generic AND model = '12-speed chain')
       END,
       p.name, p.optional, p.position
FROM catalog_build b
CROSS JOIN generic_build_part p
WHERE b.generic AND (p.type <> 'rear_shock' OR b.bike_type = 'full_suspension');
