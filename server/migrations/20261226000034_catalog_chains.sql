-- More current chains, and the makers' own wear limits per catalog entry.

-- When the maker says a model is worn out, for makers that deviate from the
-- general limit of the kind (MeasurementKind::default_limit). A component's
-- own limit (component_wear_limit) still comes first. That the kind is
-- measured on the entry's component type is checked by a test
-- (crates/api/tests/catalog.rs), like the other seed data.
CREATE TABLE catalog_item_wear_limit (
    catalog_item_id  uuid    NOT NULL REFERENCES catalog_item (id) ON DELETE CASCADE,
    kind             text    NOT NULL REFERENCES measurement_kind (key),
    -- In the unit of the kind, e.g. percent for chain_elongation.
    threshold        numeric NOT NULL CHECK (threshold > 0),
    source_url       text    NOT NULL,

    PRIMARY KEY (catalog_item_id, kind)
);

-- Several speeds where the maker names several. The part number is the
-- maker's model id where it differs from the name.
CREATE TEMPORARY TABLE chain_seed (brand text, model text, mpn text, speeds text[]) ON COMMIT DROP;

INSERT INTO chain_seed (brand, model, mpn, speeds) VALUES
    ('Shimano',    'CN-LG500',                      NULL,              '{10,11}'),
    ('Shimano',    'CN-M7100',                      NULL,              '{12}'),
    ('SRAM',       'PC-X1',                         'CN-X-1-A1',       '{11}'),
    ('SRAM',       'SX Eagle',                      NULL,              '{12}'),
    ('SRAM',       'Eagle 70 Transmission Flattop', 'CN-TTYP-70-A1',   '{12}'),
    ('SRAM',       'GX Eagle Transmission Flattop', 'CN-TTYP-GX-A1',   '{12}'),
    ('SRAM',       'X0 Eagle Transmission Flattop', 'CN-TTYP-X0-A1',   '{12}'),
    ('SRAM',       'XX Eagle Transmission Flattop', 'CN-TTYP-XX-A1',   '{12}'),
    ('SRAM',       'XX SL Eagle Transmission Flattop', 'CN-TTYP-XXSL-A1', '{12}'),
    ('SRAM',       'Apex Flattop',                  'CN-APX-D1',       '{12}'),
    ('SRAM',       'Rival E1 Flattop',              'CN-RIV-E1',       '{12,13}'),
    ('SRAM',       'Force E1 Flattop',              'CN-FRC-E1',       '{12,13}'),
    ('SRAM',       'Red E1 Flattop',                'CN-RED-E1',       '{12,13}'),
    ('Campagnolo', 'Chorus 11',                     NULL,              '{11}'),
    ('Campagnolo', 'Record 11',                     NULL,              '{11}'),
    ('Campagnolo', 'Chorus 12',                     NULL,              '{12}'),
    ('Campagnolo', 'Super Record 12',               NULL,              '{12}'),
    ('Campagnolo', 'Ekar C13',                      'CCNEKAR1X13S',    '{13}'),
    ('Campagnolo', 'Record 13',                     'CCNRECORD13',     '{13}'),
    ('KMC',        'X11SL',                         NULL,              '{11}'),
    ('KMC',        'X11EL',                         NULL,              '{11}'),
    ('KMC',        'DLC 11',                        NULL,              '{11}'),
    ('KMC',        'DLC 12',                        NULL,              '{12}'),
    ('KMC',        'e12',                           NULL,              '{12}'),
    ('KMC',        'XFLAT',                         NULL,              '{12,13}'),
    ('YBN',        'SLA110',                        NULL,              '{11}'),
    ('YBN',        'SLA1210',                       NULL,              '{12}'),
    ('YBN',        'MK12e',                         NULL,              '{12}'),
    ('Generic',    '13-speed chain',                NULL,              '{13}');

INSERT INTO catalog_item (type, brand, model, mpn, verified, generic)
SELECT 'chain', brand, model, mpn, true, brand = 'Generic' FROM chain_seed;

INSERT INTO catalog_item_interface (catalog_item_id, kind, standard)
SELECT i.id, 'chain_speed', speed
FROM chain_seed s
JOIN catalog_item i ON i.type = 'chain' AND i.brand = s.brand AND i.model = s.model
CROSS JOIN LATERAL unnest(s.speeds) AS speed;

-- SRAM: replace Eagle and Flattop chains at 0.8 %. Its 11-speed chains keep
-- the general limit, SRAM names no value for them. Neither do the other
-- makers in percent: Campagnolo gives 132.60 mm between the rollers, for
-- Shimano, KMC and YBN no published value was found.
INSERT INTO catalog_item_wear_limit (catalog_item_id, kind, threshold, source_url)
SELECT id, 'chain_elongation', 0.8,
       CASE WHEN model LIKE '%Eagle%'
            THEN 'https://support.sram.com/hc/en-us/articles/5928711817755'
            ELSE 'https://support.sram.com/hc/en-us/articles/25563525293339-When-should-the-chain-on-my-SRAM-RED-AXS-groupset-be-replaced'
       END
FROM catalog_item
WHERE type = 'chain' AND brand = 'SRAM' AND (model LIKE '%Eagle%' OR model LIKE '%Flattop');
