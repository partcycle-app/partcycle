-- A maker's interval only holds for its own products: a Halo interval has no
-- place on a DT Swiss wheel. Ours is either for one brand or model, or
-- general, for every part we know nothing more specific about.

-- The brands of the catalog, spelled as their makers do. Entries and guidance
-- point here; what users type for a part without an entry is looked up here.
CREATE TABLE catalog_brand (
    name text PRIMARY KEY CHECK (btrim(name) = name AND name ~ '[[:alnum:]]')
);
-- "DT Swiss", "DTSwiss" and "dt-swiss" are the same brand.
CREATE UNIQUE INDEX catalog_brand_spelling_key
    ON catalog_brand (regexp_replace(lower(name), '[^[:alnum:]]+', '', 'g'));

INSERT INTO catalog_brand (name)
SELECT brand FROM catalog_item
UNION SELECT maker FROM service_rule_template_interval WHERE maker IS NOT NULL
UNION SELECT brand FROM brand_wear_limit;

ALTER TABLE catalog_item
    ADD CONSTRAINT catalog_item_brand_fkey
        FOREIGN KEY (brand) REFERENCES catalog_brand (name) ON UPDATE CASCADE;
ALTER TABLE brand_wear_limit
    ADD CONSTRAINT brand_wear_limit_brand_fkey
        FOREIGN KEY (brand) REFERENCES catalog_brand (name) ON UPDATE CASCADE;

-- The brand that `typed` (brand and model in the user's words) starts with,
-- whatever the case, gaps and hyphens; NULL if it is not on the list. The web
-- app does the same while typing (web/src/lib/service/part-templates.ts).
CREATE FUNCTION catalog_brand_of(typed text) RETURNS text
LANGUAGE sql STABLE PARALLEL SAFE
RETURN (
    SELECT b.name FROM catalog_brand b
    WHERE lower(typed) ~ (
        '^[^[:alnum:]]*'
        || regexp_replace(regexp_replace(lower(b.name), '[^[:alnum:]]', '', 'g'),
                          '(.)(?=.)', '\1[^[:alnum:]]*', 'g')
        || '(?![[:alnum:]])')
    ORDER BY length(b.name) DESC LIMIT 1
);

-- The brand of a part: that of its catalog entry, else what was typed.
CREATE FUNCTION component_brand(catalog_item uuid, brand text, model text) RETURNS text
LANGUAGE sql STABLE PARALLEL SAFE
RETURN COALESCE(
    (SELECT i.brand FROM catalog_item i WHERE i.id = catalog_item AND NOT i.generic),
    catalog_brand_of(concat_ws(' ', brand, model))
);

-- Whose brand decides: that of the part, or of what is used on it. Who made
-- the chain says nothing about the wax.
ALTER TABLE service_rule_template
    ADD COLUMN maker_of text NOT NULL DEFAULT 'part' CHECK (maker_of IN ('part', 'product'));
UPDATE service_rule_template SET maker_of = 'product' WHERE key IN ('chain_wax', 'tire_sealant');

-- `maker` now says which brand an interval is for: always set for a maker's
-- own, and for ours where it is not the general one. One for a single model
-- belongs to its catalog entry (catalog_item_interval,
-- catalog_item_recommendation). Several makers can have one for a template.
ALTER TABLE service_rule_template_interval
    DROP CONSTRAINT service_rule_template_interval_key,
    DROP CONSTRAINT service_rule_template_interval_maker,
    ADD CONSTRAINT service_rule_template_interval_key
        UNIQUE NULLS NOT DISTINCT (template, source, maker, product_subtype),
    ADD CONSTRAINT service_rule_template_interval_maker
        CHECK (source <> 'manufacturer' OR maker IS NOT NULL),
    ADD CONSTRAINT service_rule_template_interval_maker_fkey
        FOREIGN KEY (maker) REFERENCES catalog_brand (name) ON UPDATE CASCADE;

-- Every template gets a general recommendation of ours. Where we had none, it
-- is the value of the maker that publishes one, as `source_url` says.
INSERT INTO service_rule_template_interval
    (template, source, interval_distance, interval_moving_time, interval_days, source_url)
SELECT m.template, 'partcycle', m.interval_distance, m.interval_moving_time, m.interval_days,
       m.source_url
FROM service_rule_template_interval m
WHERE m.source = 'manufacturer' AND m.product_subtype IS NULL AND m.template <> 'chain_wax'
  AND NOT EXISTS (SELECT 1 FROM service_rule_template_interval o
                  WHERE o.template = m.template AND o.source = 'partcycle');

-- Waxing: as for a hot wax (ZFC) while the wax is not known. For drip waxes
-- ZFC gives nothing; Silca's 160 km is the shortest a maker in the catalog
-- gives for one.
INSERT INTO service_rule_template_interval
    (template, source, interval_distance, credit, source_url)
SELECT template, source, interval_distance, credit, source_url
FROM service_rule_template_interval
WHERE template = 'chain_wax' AND source = 'partcycle' AND product_subtype = 'hot_wax';
INSERT INTO service_rule_template_interval
    (template, source, product_subtype, interval_distance, source_url)
SELECT template, 'partcycle', product_subtype, interval_distance, source_url
FROM service_rule_template_interval
WHERE template = 'chain_wax' AND source = 'manufacturer' AND product_subtype = 'drip_wax';

-- Silca's value for any wax: its waxes are hot or drip waxes, with a value each.
DELETE FROM service_rule_template_interval
WHERE template = 'chain_wax' AND source = 'manufacturer' AND product_subtype IS NULL;

-- SRAM's yearly bleed is for its brakes with DOT fluid. Those with mineral oil
-- run twice as long, and they are all it makes for mountain bikes today. So
-- the value goes to the models instead of the brand; any other SRAM brake
-- gets our general one, a year as well.
DELETE FROM service_rule_template_interval
WHERE template = 'brake_bleed' AND source = 'manufacturer' AND maker = 'SRAM';
INSERT INTO catalog_item (type, brand, model, verified)
SELECT 'brake', 'SRAM', model, true
FROM unnest(ARRAY[
    'DB4', 'DB6', 'DB8', 'Motive Bronze', 'Motive Silver', 'Motive Ultimate',
    'Maven Base', 'Maven Bronze', 'Maven Silver', 'Maven Ultimate'
]) AS model;
INSERT INTO catalog_item_interval (catalog_item_id, template, interval_days, source_url)
SELECT id, 'brake_bleed', 730,
       'https://www.sram.com/en/learn/brake-welcome-guide/brake-service-guide'
FROM catalog_item WHERE type = 'brake' AND brand = 'SRAM';

-- RockShox gives the damper service of its shocks by model, 200 ride hours for
-- Deluxe and Super Deluxe.
INSERT INTO catalog_item (type, subtype, brand, model, verified) VALUES
    ('rear_shock', 'air',  'RockShox', 'Deluxe Select+',             true),
    ('rear_shock', 'air',  'RockShox', 'Deluxe Ultimate',            true),
    ('rear_shock', 'air',  'RockShox', 'Super Deluxe Ultimate',      true),
    ('rear_shock', 'coil', 'RockShox', 'Super Deluxe Coil Ultimate', true);
INSERT INTO catalog_item_interval (catalog_item_id, template, interval_moving_time, source_url)
SELECT id, 'rear_shock_damper_service', 200 * 3600,
       'https://support.rockshox.com/hc/en-us/articles/4412306753947-How-often-should-I-service-my-RockShox-product'
FROM catalog_item WHERE type = 'rear_shock' AND brand = 'RockShox';
