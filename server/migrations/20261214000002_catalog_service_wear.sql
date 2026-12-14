-- Parts catalog, maintenance (service events and rules), measurements and wear limits.
--
-- Units follow the core model: distances in metres, durations in seconds.

-- Kinds of catalog entries. Most match a component type (chain, tire ...);
-- consumables such as lubricants or tyre sealant have no component type.
CREATE TABLE catalog_type (
    key             text PRIMARY KEY,
    -- Set when entries of this kind describe a component model.
    component_type  text REFERENCES component_type (key)
);

INSERT INTO catalog_type (key, component_type)
SELECT key, key FROM component_type WHERE key <> 'bike';

INSERT INTO catalog_type (key, component_type) VALUES
    ('lubricant', NULL),
    ('sealant',   NULL);

-- Shared catalog of component models and consumables. Basis for autocomplete
-- and for statistics per model. Entries suggested by users start unverified.
CREATE TABLE catalog_item (
    id            uuid        PRIMARY KEY DEFAULT uuidv7(),
    type          text        NOT NULL REFERENCES catalog_type (key),
    brand         text        NOT NULL CHECK (btrim(brand) <> ''),
    model         text        NOT NULL CHECK (btrim(model) <> ''),
    -- Type specific data, e.g. {"speeds": 12} for chains or {"form": "hot_wax"} for lubricants.
    specs         jsonb       NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(specs) = 'object'),
    verified      boolean     NOT NULL DEFAULT false,
    suggested_by  uuid        REFERENCES app_user (id) ON DELETE SET NULL,
    created_at    timestamptz NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX catalog_item_type_brand_model_key
    ON catalog_item (type, lower(brand), lower(model));

ALTER TABLE component
    ADD COLUMN catalog_item_id uuid REFERENCES catalog_item (id) ON DELETE SET NULL;

-- That the catalog entry fits the component's type (a chain points to a chain model)
-- is checked by the application.

CREATE INDEX component_catalog_item_idx ON component (catalog_item_id)
    WHERE catalog_item_id IS NOT NULL;

-- Maintenance performed on a component, e.g. waxing a chain or bleeding brakes.
CREATE TABLE service_event (
    id            uuid        PRIMARY KEY DEFAULT uuidv7(),
    component_id  uuid        NOT NULL REFERENCES component (id) ON DELETE CASCADE,
    performed_at  timestamptz NOT NULL,
    -- wax, lube, clean, bleed, sealant_refresh ...
    kind          text        NOT NULL CHECK (kind ~ '^[a-z][a-z0-9_]*$'),
    -- Product used, e.g. the wax. Must be a consumable, checked by the application.
    product_id    uuid        REFERENCES catalog_item (id) ON DELETE SET NULL,
    notes         text,
    created_at    timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX service_event_component_idx ON service_event (component_id, kind, performed_at);

-- Recurring maintenance and consumables (wax, sealant) with a reminder.
-- The rule is due at whichever interval is reached first, counted from the
-- latest service_event of the same kind on the component.
CREATE TABLE service_rule (
    id                    uuid        PRIMARY KEY DEFAULT uuidv7(),
    component_id          uuid        NOT NULL REFERENCES component (id) ON DELETE CASCADE,
    kind                  text        NOT NULL CHECK (kind ~ '^[a-z][a-z0-9_]*$'),
    interval_distance     bigint      CHECK (interval_distance > 0),     -- metres
    interval_moving_time  integer     CHECK (interval_moving_time > 0),  -- seconds
    interval_days         integer     CHECK (interval_days > 0),
    notify                boolean     NOT NULL DEFAULT true,
    created_at            timestamptz NOT NULL DEFAULT now(),

    CONSTRAINT service_rule_has_interval CHECK (
        num_nonnulls(interval_distance, interval_moving_time, interval_days) > 0
    ),
    CONSTRAINT service_rule_component_kind_key UNIQUE (component_id, kind)
);

-- A measured value used to track wear and later to calibrate the forecast,
-- e.g. chain elongation from a checker or a comparison with a new chain.
CREATE TABLE measurement (
    id            uuid        PRIMARY KEY DEFAULT uuidv7(),
    component_id  uuid        NOT NULL REFERENCES component (id) ON DELETE CASCADE,
    measured_at   timestamptz NOT NULL,
    -- chain_elongation, tread_depth, pad_thickness, rotor_thickness ...
    kind          text        NOT NULL CHECK (kind ~ '^[a-z][a-z0-9_]*$'),
    value         numeric     NOT NULL CHECK (value >= 0),
    -- percent, mm ...
    unit          text        NOT NULL CHECK (btrim(unit) <> ''),
    -- How it was measured: checker_tool, reference_chain, caliper ...
    tool          text,
    notes         text,
    created_at    timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX measurement_component_idx ON measurement (component_id, kind, measured_at);

-- Limit at which a component should be replaced. Overrides component_type.default_limit.
-- metric 'distance' is in metres, 'moving_time' in seconds, 'measurement' is
-- compared with the latest measurement of measurement_kind (in its unit).
CREATE TABLE wear_limit (
    id                uuid    PRIMARY KEY DEFAULT uuidv7(),
    component_id      uuid    NOT NULL REFERENCES component (id) ON DELETE CASCADE,
    metric            text    NOT NULL CHECK (metric IN ('distance', 'moving_time', 'measurement')),
    measurement_kind  text,
    threshold         numeric NOT NULL CHECK (threshold > 0),

    CONSTRAINT wear_limit_measurement_kind CHECK (
        (metric = 'measurement') = (measurement_kind IS NOT NULL)
    ),
    CONSTRAINT wear_limit_component_metric_key
        UNIQUE NULLS NOT DISTINCT (component_id, metric, measurement_kind)
);
