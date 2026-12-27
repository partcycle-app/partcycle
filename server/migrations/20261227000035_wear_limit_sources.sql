-- A wear limit comes from the part's maker, from us or from the user, like
-- the interval of a service rule. Exactly one is active. This table holds
-- what the user chose; a part without a row takes the maker's limit, else
-- ours. The user's own value stays to switch back to.
ALTER TABLE component_wear_limit
    ALTER COLUMN threshold DROP NOT NULL,
    ADD COLUMN source text NOT NULL DEFAULT 'own',
    -- When the user set their own value.
    ADD COLUMN set_at timestamptz DEFAULT now(),
    ADD CONSTRAINT component_wear_limit_source_check
        CHECK (source IN ('manufacturer', 'partcycle', 'own')),
    ADD CONSTRAINT component_wear_limit_own_check
        CHECK (source <> 'own' OR threshold IS NOT NULL),
    ADD CONSTRAINT component_wear_limit_set_at_check
        CHECK ((threshold IS NULL) = (set_at IS NULL));

-- The defaults were only for the rows there are.
ALTER TABLE component_wear_limit
    ALTER COLUMN source DROP DEFAULT,
    ALTER COLUMN set_at DROP DEFAULT;

-- Whether the limit only holds when measured with a tool the maker approves;
-- `source_url` says where to find them.
ALTER TABLE catalog_item_wear_limit
    ADD COLUMN approved_tool boolean NOT NULL DEFAULT false;

-- SRAM: "Replace the chain when it reaches 0.8% on an approved chain checker."
UPDATE catalog_item_wear_limit l
SET approved_tool = true
FROM catalog_item i
WHERE i.id = l.catalog_item_id AND i.brand = 'SRAM' AND l.kind = 'chain_elongation';

-- Limits a maker gives for all its parts of a kind, whatever the model.
CREATE TABLE brand_wear_limit (
    brand      text    NOT NULL,
    kind       text    NOT NULL REFERENCES measurement_kind (key),
    threshold  numeric NOT NULL CHECK (threshold > 0),
    source_url text    NOT NULL,

    PRIMARY KEY (brand, kind)
);

INSERT INTO brand_wear_limit (brand, kind, threshold, source_url) VALUES
    ('Shimano', 'pad_thickness',   0.5, 'https://si.shimano.com/en/pdfs/um/8KZ0A/UM-8KZ0A-005-ENG.pdf'),
    ('Shimano', 'rotor_thickness', 1.5, 'https://si.shimano.com/en/pdfs/um/8KZ0A/UM-8KZ0A-005-ENG.pdf');
