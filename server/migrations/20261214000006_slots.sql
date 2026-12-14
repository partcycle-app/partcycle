-- Slots belong to the parent type: a rear wheel has two bearing slots, a
-- freehub, a cassette, a tyre and a rotor; a bike has a front and a rear
-- wheel, a chain and so on. Each slot takes one component of one type, and a
-- mount always names its slot, so the existing exclusion constraint
-- mount_slot_no_overlap ensures one component per slot at a time.
--
-- The wheelset type is replaced by separate front and rear wheels, which can
-- be swapped independently. Pre-alpha: this migration refuses to run if a
-- database already holds wheelsets or mounts without a slot.

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM component WHERE type = 'wheelset')
       OR EXISTS (SELECT 1 FROM mount WHERE slot IS NULL) THEN
        RAISE EXCEPTION 'database holds wheelsets or unslotted mounts; recreate the development database';
    END IF;
END $$;

INSERT INTO component_type (key, default_limit, counted_activity_types) VALUES
    ('front_wheel',     NULL, '{ride,gravel_ride,mtb_ride}'),
    ('rear_wheel',      NULL, '{ride,gravel_ride,mtb_ride}'),
    ('freehub',         NULL, '{ride,gravel_ride,mtb_ride}'),
    ('bearing',         NULL, '{ride,gravel_ride,mtb_ride}'),
    -- Pedalling wears the bottom bracket on the trainer too.
    ('bottom_bracket',  NULL, '{ride,gravel_ride,mtb_ride,virtual_ride}'),
    ('headset',         NULL, '{ride,gravel_ride,mtb_ride}');

INSERT INTO catalog_type (key, component_type)
SELECT key, key FROM component_type
WHERE key IN ('front_wheel', 'rear_wheel', 'freehub', 'bearing', 'bottom_bracket', 'headset');

DELETE FROM catalog_type WHERE key = 'wheelset';
DELETE FROM component_type WHERE key = 'wheelset';

ALTER TABLE component_type DROP COLUMN allowed_slots;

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

ALTER TABLE mount ALTER COLUMN slot SET NOT NULL;
