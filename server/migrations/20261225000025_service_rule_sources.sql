-- Where a rule's interval comes from. A rule has up to three intervals to
-- choose from: the manufacturer's, PartCycle's recommendation and the
-- user's own. Exactly one is active; its values are the interval_* columns,
-- so a changed recommendation never moves a rule by itself.
ALTER TABLE service_rule
    ADD COLUMN interval_source          text    NOT NULL DEFAULT 'own'
        CHECK (interval_source IN ('manufacturer', 'partcycle', 'own')),
    -- The user's own interval while another one is active, to switch back to.
    ADD COLUMN own_interval_distance    bigint  CHECK (own_interval_distance > 0),
    ADD COLUMN own_interval_moving_time integer CHECK (own_interval_moving_time > 0),
    ADD COLUMN own_interval_days        integer CHECK (own_interval_days > 0);

-- The intervals a template offers, at most one per source. Replaces
-- interval_* and source_url of service_rule_template, which mixed makers'
-- values with our estimates. The version online still reads those; drop them
-- in a later release.
CREATE TABLE service_rule_template_interval (
    template              text    NOT NULL REFERENCES service_rule_template (key),
    source                text    NOT NULL CHECK (source IN ('manufacturer', 'partcycle')),
    -- Whose guidance it is.
    maker                 text,
    interval_distance     bigint  CHECK (interval_distance > 0),     -- metres
    interval_moving_time  integer CHECK (interval_moving_time > 0),  -- seconds
    interval_days         integer CHECK (interval_days > 0),
    -- The guidance itself, or what our recommendation is based on.
    source_url            text    NOT NULL,

    PRIMARY KEY (template, source),
    CONSTRAINT service_rule_template_interval_has_interval CHECK (
        num_nonnulls(interval_distance, interval_moving_time, interval_days) > 0
    ),
    CONSTRAINT service_rule_template_interval_maker CHECK (
        (source = 'manufacturer') = (maker IS NOT NULL)
    )
);

-- Values taken from a maker as they are.
INSERT INTO service_rule_template_interval
    (template, source, maker, interval_distance, interval_moving_time, interval_days, source_url)
SELECT t.key, 'manufacturer', m.maker, t.interval_distance, t.interval_moving_time,
       t.interval_days, t.source_url
FROM service_rule_template t
JOIN (VALUES
    ('chain_wax',                  'Silca'),
    ('tire_sealant',               'Stan''s'),
    ('bike_brake_bleed',           'SRAM'),
    ('front_wheel_true',           'Halo'),
    ('rear_wheel_true',            'Halo'),
    ('fork_lower_leg_service',     'RockShox'),
    ('fork_damper_service',        'FOX'),
    ('rear_shock_air_can_service', 'RockShox'),
    ('rear_shock_damper_service',  'FOX')
) AS m (key, maker) USING (key);

-- Our own estimates so far: no maker gives a distance for these.
INSERT INTO service_rule_template_interval
    (template, source, interval_distance, source_url)
SELECT key, 'partcycle', interval_distance, source_url
FROM service_rule_template
WHERE key IN ('pads_check', 'front_wheel_hub_service', 'rear_wheel_hub_service', 'freehub_service');

INSERT INTO service_rule_template_interval
    (template, source, maker, interval_days, source_url)
VALUES
    -- DT Swiss: full hub service every 12 months, small service (freewheel
    -- body and system) every 6 months under normal conditions.
    ('front_wheel_hub_service', 'manufacturer', 'DT Swiss', 365,
     'https://nuxx.net/files/bicycle/dtswiss/Spline_Wheels_Technical_Manual_V2022.03.pdf'),
    ('rear_wheel_hub_service', 'manufacturer', 'DT Swiss', 365,
     'https://nuxx.net/files/bicycle/dtswiss/Spline_Wheels_Technical_Manual_V2022.03.pdf'),
    ('freehub_service', 'manufacturer', 'DT Swiss', 180,
     'https://nuxx.net/files/bicycle/dtswiss/Spline_Wheels_Technical_Manual_V2022.03.pdf');

-- Existing rules did not record their source: an interval equal to an offered
-- one came from there, any other is the user's own.
WITH offered AS (
    SELECT r.id, i.source, i.interval_distance, i.interval_moving_time, i.interval_days
    FROM service_rule r
    JOIN component c ON c.id = r.component_id
    JOIN service_rule_template t ON t.component_type = c.type AND t.kind = r.kind
    JOIN service_rule_template_interval i ON i.template = t.key
  UNION ALL
    SELECT r.id, 'manufacturer', i.interval_distance, i.interval_moving_time, i.interval_days
    FROM service_rule r
    JOIN component c ON c.id = r.component_id
    JOIN service_rule_template t ON t.component_type = c.type AND t.kind = r.kind
    JOIN catalog_item_interval i ON i.template = t.key
    WHERE i.catalog_item_id = c.catalog_item_id
       OR EXISTS (SELECT 1 FROM service_event e
                  WHERE e.component_id = r.component_id AND e.kind = r.kind
                    AND e.product_id = i.catalog_item_id)
)
UPDATE service_rule r
SET interval_source = m.source
FROM (
    SELECT r.id, min(o.source) AS source  -- 'manufacturer' first
    FROM service_rule r
    JOIN offered o ON o.id = r.id
     AND (o.interval_distance, o.interval_moving_time, o.interval_days)
         IS NOT DISTINCT FROM (r.interval_distance, r.interval_moving_time, r.interval_days)
    GROUP BY r.id
) m
WHERE m.id = r.id;
