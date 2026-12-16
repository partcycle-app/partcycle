-- Suggested service rules per component type, which users adopt with one
-- step (POST /v1/service-rules with "template"). Nothing is created
-- automatically. Intervals follow the maker guidance in source_url.
CREATE TABLE service_rule_template (
    key                   text    PRIMARY KEY CHECK (key ~ '^[a-z][a-z0-9_]*$'),
    component_type        text    NOT NULL REFERENCES component_type (key),
    kind                  text    NOT NULL CHECK (kind ~ '^[a-z][a-z0-9_]*$'),
    interval_distance     bigint  CHECK (interval_distance > 0),     -- metres
    interval_moving_time  integer CHECK (interval_moving_time > 0),  -- seconds
    interval_days         integer CHECK (interval_days > 0),
    -- Where the interval comes from.
    source_url            text    NOT NULL,
    -- Display order within the component type.
    position              integer NOT NULL,

    CONSTRAINT service_rule_template_has_interval CHECK (
        num_nonnulls(interval_distance, interval_moving_time, interval_days) > 0
    ),
    CONSTRAINT service_rule_template_type_kind_key UNIQUE (component_type, kind)
);

INSERT INTO service_rule_template
    (key, component_type, kind, interval_distance, interval_days, source_url, position)
VALUES
    -- Silca: a hot-waxed chain runs about 200-250 miles per waxing in good conditions.
    ('chain_wax', 'chain', 'wax', 400000, NULL,
     'https://silca.gorgias.help/en-US/how-do-i-maintain-my-waxed-chain-265361', 1),
    -- Stan's: sealant lasts 2 to 7 months; check or refresh it every three months.
    ('tire_sealant', 'tire', 'sealant_refresh', NULL, 90,
     'https://stans-etkmsbgxoap.gorgias.help/en-US/how-long-will-the-sealant-last-in-my-tire-440960', 1),
    -- SRAM: bleed DOT brakes at least once a year. The brakes have no
    -- component type yet, so the rule sits on the bike.
    ('bike_brake_bleed', 'bike', 'brake_bleed', NULL, 365,
     'https://support.sram.com/hc/en-us/articles/5927419450651-How-often-should-I-bleed-my-SRAM-DOT-brakes', 1);
