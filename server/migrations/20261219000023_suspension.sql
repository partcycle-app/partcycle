-- Suspension: forks and rear shocks as parts of the bike, with the service
-- kinds their makers ask for. Suspension wears with riding time, so these
-- kinds count moving time (makers give ride hours); see ServiceKind in
-- crates/api/src/services.rs.

INSERT INTO component_type (key, counted_activity_types) VALUES
    ('fork',       '{ride,gravel_ride,mtb_ride,e_bike_ride,e_mtb_ride}'),
    ('rear_shock', '{ride,gravel_ride,mtb_ride,e_bike_ride,e_mtb_ride}');

INSERT INTO catalog_type (key, component_type) VALUES
    ('fork',       'fork'),
    ('rear_shock', 'rear_shock');

INSERT INTO catalog_subtype (catalog_type, key, position) VALUES
    ('fork',       'air',   1),
    ('fork',       'coil',  2),
    ('fork',       'rigid', 3),
    ('rear_shock', 'air',   1),
    ('rear_shock', 'coil',  2);

-- Bike slots that exist only on some bike types (NULL = on every type).
-- Mirrors BikeType (crates/api/src/bikes.rs); only for parent_type 'bike'.
-- A bike without a type has none of these slots.
ALTER TABLE slot
    ADD COLUMN bike_types text[],
    ADD CONSTRAINT slot_bike_types_on_bikes
        CHECK (bike_types IS NULL OR parent_type = 'bike'),
    ADD CONSTRAINT slot_bike_types_known
        CHECK (bike_types <@ '{road,gravel,hardtail,full_suspension}'::text[]);

-- Every bike has a fork (rigid on most road bikes); only full suspension
-- bikes have a rear shock.
INSERT INTO slot (parent_type, key, child_type, position, bike_types) VALUES
    ('bike', 'fork',       'fork',       8, NULL),
    ('bike', 'rear_shock', 'rear_shock', 9, '{full_suspension}');

INSERT INTO service_kind (key) VALUES
    ('lower_leg_service'), ('air_can_service'), ('damper_service');

-- Ride hours from maker guidance. RockShox: lower leg service (fork) and
-- air can service (shock) every 50 hours. Full service of damper and spring:
-- FOX asks for 125 hours or yearly, RockShox for 100 or 200 hours by model
-- year; we take FOX's 125 hours, the stricter current value. Moving time
-- only, like the wheels: makers add "or yearly", which the user may set.
INSERT INTO service_rule_template
    (key, component_type, kind, interval_moving_time, source_url, position)
VALUES
    ('fork_lower_leg_service', 'fork', 'lower_leg_service', 50 * 3600,
     'https://support.rockshox.com/hc/en-us/articles/4412306753947-How-often-should-I-service-my-RockShox-product', 1),
    ('fork_damper_service', 'fork', 'damper_service', 125 * 3600,
     'https://ridefox.com/blogs/stories/why-use-fox-service-centers', 2),
    ('rear_shock_air_can_service', 'rear_shock', 'air_can_service', 50 * 3600,
     'https://support.rockshox.com/hc/en-us/articles/4412306753947-How-often-should-I-service-my-RockShox-product', 1),
    ('rear_shock_damper_service', 'rear_shock', 'damper_service', 125 * 3600,
     'https://ridefox.com/blogs/stories/why-use-fox-service-centers', 2);
