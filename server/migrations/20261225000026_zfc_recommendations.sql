-- Our recommendations for waxing, based on the published advice and tests of
-- Zero Friction Cycling (ZFC, https://zerofrictioncycling.com.au). Only the
-- intervals drawn from them are here, not ZFC's test data.

-- Whose work a recommendation of ours rests on, named wherever it is shown
-- ("Based on ZFC").
ALTER TABLE service_rule_template_interval
    ADD COLUMN credit text CHECK (btrim(credit) <> ''),
    ADD CONSTRAINT service_rule_template_interval_credit CHECK (
        credit IS NULL OR source = 'partcycle'
    );

-- Our recommendation for one catalog entry, next to its maker's guidance in
-- catalog_item_interval. Wins over the template's.
CREATE TABLE catalog_item_recommendation (
    catalog_item_id       uuid    NOT NULL REFERENCES catalog_item (id) ON DELETE CASCADE,
    template              text    NOT NULL REFERENCES service_rule_template (key),
    interval_distance     bigint  CHECK (interval_distance > 0),     -- metres
    interval_moving_time  integer CHECK (interval_moving_time > 0),  -- seconds
    interval_days         integer CHECK (interval_days > 0),
    credit                text    CHECK (btrim(credit) <> ''),
    -- What it is based on.
    source_url            text    NOT NULL,

    PRIMARY KEY (catalog_item_id, template),
    CONSTRAINT catalog_item_recommendation_has_interval CHECK (
        num_nonnulls(interval_distance, interval_moving_time, interval_days) > 0
    )
);

INSERT INTO catalog_item (type, subtype, brand, model, verified) VALUES
    ('lubricant', 'hot_wax', 'Rex',    'Black Diamond Hot Wax', true),
    ('lubricant', 'hot_wax', 'Squirt', 'Performance Hot Wax',   true)
ON CONFLICT DO NOTHING;

-- "In normal dry road conditions ZFC recommends to re-wax by approx 300km."
-- ZFC names no distance for drip waxes in general, so they have none.
INSERT INTO service_rule_template_interval
    (template, source, product_subtype, interval_distance, credit, source_url)
VALUES
    ('chain_wax', 'partcycle', 'hot_wax', 300000, 'ZFC',
     'https://zerofrictioncycling.com.au/wax-instructions/');

-- Dry road, from two files linked on the page in source_url: "Wax choice
-- matrix V1" (November 2026) and the full test data (December 2026). The
-- matrix says how often a chain is waxed per
-- 10,000 km: 30 times is every 333 km, 15 times every 667 km, rounded down
-- to 300 and 650 km. Of a range it is the more frequent end.
INSERT INTO catalog_item_recommendation
    (catalog_item_id, template, interval_distance, credit, source_url)
SELECT c.id, 'chain_wax', v.distance, 'ZFC', 'https://zerofrictioncycling.com.au/lubetesting/'
FROM (VALUES
    ('Molten Speed Wax', 'Molten Speed Wax', 300000),
    ('Silca', 'Secret Chain Blend', 300000),
    ('CeramicSpeed', 'UFO Speed Wax', 300000),
    ('CeramicSpeed', 'UFO Wax Ultra Endurance', 650000),
    ('Rex', 'Black Diamond Hot Wax', 650000),
    -- 10 to 15 times.
    ('Cyclowax', 'Race Wax', 650000),
    -- The matrix says 20 times, but only for a chain stripped before every
    -- waxing; otherwise it drops to the level of the 300 km waxes.
    ('Squirt', 'Performance Hot Wax', 300000),
    -- Single application longevity test, dry road: wear picks up after what
    -- ZFC puts at 300 km of real riding.
    ('CeramicSpeed', 'UFO Drip All Conditions', 300000)
) AS v (brand, model, distance)
JOIN catalog_item c ON c.type = 'lubricant' AND c.brand = v.brand AND c.model = v.model;
