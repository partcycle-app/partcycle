-- The front and the rear brake as parts of their own (caliper, hose and
-- lever). Pads and rotors wear and are swapped more often, so they stay parts
-- beside them. Bleeding was a rule on the bike, which counted from its first
-- ride; a brake counts from the day it was mounted.
--
-- The version online before this one must know the type `brake`.

INSERT INTO component_type (key, counted_activity_types) VALUES
    ('brake', '{ride,gravel_ride,mtb_ride,e_bike_ride,e_mtb_ride}');

INSERT INTO catalog_type (key, component_type) VALUES ('brake', 'brake');

-- Before the pads.
UPDATE slot SET position = position + 2
WHERE parent_type = 'bike'
  AND position >= (SELECT position FROM slot WHERE parent_type = 'bike' AND key = 'pads_front');
INSERT INTO slot (parent_type, key, child_type, position)
SELECT 'bike', v.key, 'brake', p.position - v.before
FROM (VALUES ('brake_front', 2), ('brake_rear', 1)) AS v (key, before)
JOIN slot p ON p.parent_type = 'bike' AND p.key = 'pads_front';

-- The template moves from the bike to the brake.
INSERT INTO service_rule_template
    (key, component_type, kind, interval_days, source_url, position)
SELECT 'brake_bleed', 'brake', kind, interval_days, source_url, 1
FROM service_rule_template WHERE key = 'bike_brake_bleed';
UPDATE service_rule_template_interval SET template = 'brake_bleed'
WHERE template = 'bike_brake_bleed';
UPDATE catalog_item_interval SET template = 'brake_bleed'
WHERE template = 'bike_brake_bleed';
DELETE FROM service_rule_template WHERE key = 'bike_brake_bleed';

-- Both brakes in every generic build, before the pads.
UPDATE catalog_build_part p SET position = p.position + 2
FROM catalog_build b, catalog_build_part pads
WHERE b.id = p.build_id AND b.generic
  AND pads.build_id = p.build_id AND pads.path = 'pads_front'
  AND p.position >= pads.position;
INSERT INTO catalog_build_part (build_id, path, component_type, name, position)
SELECT b.id, v.path, 'brake', v.name, pads.position - v.before
FROM catalog_build b
JOIN catalog_build_part pads ON pads.build_id = b.id AND pads.path = 'pads_front'
CROSS JOIN (VALUES ('brake_front', 'Front brake', 2), ('brake_rear', 'Rear brake', 1))
    AS v (path, name, before)
WHERE b.generic;

-- Bikes whose brakes were bled, or are to be: they get both brakes, and each
-- takes over the rule, how far it was pushed back and the services. The due
-- date stays the same until the rider corrects the day of a brake.
DO $$
DECLARE
    bike   record;
    front  uuid;
    rear   uuid;
BEGIN
    FOR bike IN
        SELECT c.id, c.user_id, c.retired_at,
               -- A rule from a given day on: the parts were new then.
               r.starts_at IS NOT NULL AS since_rule,
               CASE WHEN r.starts_at IS NULL THEN c.initial_distance ELSE 0 END AS distance,
               CASE WHEN r.starts_at IS NULL THEN c.initial_moving_time ELSE 0 END AS moving_time,
               LEAST(
                   COALESCE(r.starts_at, LEAST(
                       c.created_at,
                       (SELECT min(m.mounted_at) FROM mount m WHERE m.parent_id = c.id),
                       (SELECT min(a.started_at) FROM activity a WHERE a.bike_id = c.id))),
                   -- On a bike retired before that, they were still there.
                   c.retired_at - interval '1 second') AS mounted_at
        FROM component c
        LEFT JOIN service_rule r
            ON r.component_id = c.id AND r.kind = 'brake_bleed'
           AND NOT r.from_start AND r.starts_at <= now()
        WHERE c.type = 'bike'
          AND (EXISTS (SELECT 1 FROM service_rule x
                       WHERE x.component_id = c.id AND x.kind = 'brake_bleed')
               OR EXISTS (SELECT 1 FROM service_event e
                          WHERE e.component_id = c.id AND e.kind = 'brake_bleed'))
    LOOP
        INSERT INTO component
            (user_id, type, name, initial_distance, initial_moving_time, retired_at)
        VALUES (bike.user_id, 'brake', 'Front brake', bike.distance, bike.moving_time, bike.retired_at)
        RETURNING id INTO front;
        INSERT INTO component
            (user_id, type, name, initial_distance, initial_moving_time, retired_at)
        VALUES (bike.user_id, 'brake', 'Rear brake', bike.distance, bike.moving_time, bike.retired_at)
        RETURNING id INTO rear;
        -- Like the other parts of a retired bike, they came off with it.
        INSERT INTO mount (user_id, child_id, parent_id, slot, mounted_at, unmounted_at) VALUES
            (bike.user_id, front, bike.id, 'brake_front', bike.mounted_at, bike.retired_at),
            (bike.user_id, rear,  bike.id, 'brake_rear',  bike.mounted_at, bike.retired_at);

        IF bike.since_rule THEN
            UPDATE service_rule SET from_start = true
            WHERE component_id = bike.id AND kind = 'brake_bleed';
        END IF;

        -- A copy for the rear brake; the front one takes the rows themselves.
        INSERT INTO service_rule
            (component_id, kind, interval_distance, interval_moving_time, interval_days,
             interval_source, own_interval_distance, own_interval_moving_time, own_interval_days,
             notify, created_at, starts_at, from_start, reminded_from)
        SELECT rear, kind, interval_distance, interval_moving_time, interval_days,
               interval_source, own_interval_distance, own_interval_moving_time, own_interval_days,
               notify, created_at, starts_at, from_start, reminded_from
        FROM service_rule WHERE component_id = bike.id AND kind = 'brake_bleed';
        INSERT INTO service_rule_deferral
            (component_id, kind, inspected_at, extend_distance, extend_moving_time, extend_days,
             interval_distance, interval_moving_time, interval_days,
             used_distance, used_moving_time, notes, created_at)
        SELECT rear, kind, inspected_at, extend_distance, extend_moving_time, extend_days,
               interval_distance, interval_moving_time, interval_days,
               used_distance, used_moving_time, notes, created_at
        FROM service_rule_deferral WHERE component_id = bike.id AND kind = 'brake_bleed';
        INSERT INTO service_event (component_id, performed_at, kind, product_id, notes, created_at)
        SELECT rear, performed_at, kind, product_id, notes, created_at
        FROM service_event WHERE component_id = bike.id AND kind = 'brake_bleed';

        UPDATE service_rule SET component_id = front
        WHERE component_id = bike.id AND kind = 'brake_bleed';
        UPDATE service_rule_deferral SET component_id = front
        WHERE component_id = bike.id AND kind = 'brake_bleed';
        UPDATE service_event SET component_id = front
        WHERE component_id = bike.id AND kind = 'brake_bleed';
    END LOOP;
END $$;
