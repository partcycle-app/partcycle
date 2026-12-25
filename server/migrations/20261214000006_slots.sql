-- Slots belong to the parent type: a rear wheel has two bearing slots, a
-- freehub, a cassette, a tyre and a rotor; a bike has a front and a rear
-- wheel, a chain and so on. Each slot takes one component of one type, and a
-- mount always names its slot, so the existing exclusion constraint
-- mount_slot_no_overlap ensures one component per slot at a time.

INSERT INTO component_type (key, counted_activity_types) VALUES
    ('front_wheel',     '{ride,gravel_ride,mtb_ride,e_bike_ride,e_mtb_ride}'),
    ('rear_wheel',      '{ride,gravel_ride,mtb_ride,e_bike_ride,e_mtb_ride}'),
    ('freehub',         '{ride,gravel_ride,mtb_ride,e_bike_ride,e_mtb_ride}'),
    ('bearing',         '{ride,gravel_ride,mtb_ride,e_bike_ride,e_mtb_ride}'),
    -- Pedalling wears the bottom bracket on the trainer too.
    ('bottom_bracket',  '{ride,gravel_ride,mtb_ride,e_bike_ride,e_mtb_ride,virtual_ride}'),
    ('headset',         '{ride,gravel_ride,mtb_ride,e_bike_ride,e_mtb_ride}');

INSERT INTO catalog_type (key, component_type)
SELECT key, key FROM component_type
WHERE key IN ('front_wheel', 'rear_wheel', 'freehub', 'bearing', 'bottom_bracket', 'headset');

CREATE TABLE slot (
    parent_type  text    NOT NULL REFERENCES component_type (key),
    key          text    NOT NULL CHECK (key ~ '^[a-z][a-z0-9_]*$'),
    child_type   text    NOT NULL REFERENCES component_type (key),
    -- Display order within the parent.
    position     integer NOT NULL,

    PRIMARY KEY (parent_type, key),
    CONSTRAINT slot_not_self CHECK (parent_type <> child_type)
);

INSERT INTO slot (parent_type, key, child_type, position) VALUES
    ('bike',        'front_wheel',     'front_wheel',     1),
    ('bike',        'rear_wheel',      'rear_wheel',      2),
    ('bike',        'chain',           'chain',           3),
    ('bike',        'bottom_bracket',  'bottom_bracket',  4),
    ('bike',        'headset',         'headset',         5),
    ('bike',        'pads_front',      'pads',            6),
    ('bike',        'pads_rear',       'pads',            7),

    ('front_wheel', 'tire',            'tire',            1),
    ('front_wheel', 'rotor',           'rotor',           2),
    ('front_wheel', 'bearing_left',    'bearing',         3),
    ('front_wheel', 'bearing_right',   'bearing',         4),

    ('rear_wheel',  'tire',            'tire',            1),
    ('rear_wheel',  'cassette',        'cassette',        2),
    ('rear_wheel',  'freehub',         'freehub',         3),
    ('rear_wheel',  'rotor',           'rotor',           4),
    ('rear_wheel',  'bearing_left',    'bearing',         5),
    ('rear_wheel',  'bearing_right',   'bearing',         6);
