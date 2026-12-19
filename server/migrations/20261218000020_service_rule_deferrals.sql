-- "Checked, still fine": the user inspected a component that a service rule
-- says is due (or soon due) and pushes the rule's due point back by some
-- distance, moving time or days. The rule's intervals stay as they are; the
-- extension holds for the current cycle only, so the next service of the
-- rule's kind starts afresh.
--
-- A deferral belongs to the component and service kind, like the cycle it
-- extends, not to the rule: deleting the rule keeps the record. Together
-- with the usage seen at the inspection it is the data to refine intervals
-- later ("tyres of this model are still fine 30 % past the interval").
CREATE TABLE service_rule_deferral (
    id                    uuid        PRIMARY KEY DEFAULT uuidv7(),
    component_id          uuid        NOT NULL REFERENCES component (id) ON DELETE CASCADE,
    kind                  text        NOT NULL CHECK (kind ~ '^[a-z][a-z0-9_]*$'),
    inspected_at          timestamptz NOT NULL,
    -- How far the due point moves.
    extend_distance       bigint      CHECK (extend_distance > 0),       -- metres
    extend_moving_time    integer     CHECK (extend_moving_time > 0),    -- seconds
    extend_days           integer     CHECK (extend_days > 0),
    -- The rule's intervals at the inspection.
    interval_distance     bigint,
    interval_moving_time  integer,
    interval_days         integer,
    -- Usage since the cycle started, at the inspection.
    used_distance         bigint      NOT NULL CHECK (used_distance >= 0),
    used_moving_time      bigint      NOT NULL CHECK (used_moving_time >= 0),
    notes                 text,
    created_at            timestamptz NOT NULL DEFAULT now(),

    CONSTRAINT service_rule_deferral_extends CHECK (
        num_nonnulls(extend_distance, extend_moving_time, extend_days) > 0
    )
);

CREATE INDEX service_rule_deferral_component_idx
    ON service_rule_deferral (component_id, kind, inspected_at);

-- Brake pads get checked, not replaced on a schedule: SRAM says to inspect
-- them regularly (more often in wet, sandy or dirty conditions) and to
-- replace them at 3 mm total thickness (backing plate and pad); Shimano at
-- 0.5 mm of pad material. Pads wear with braking, i.e. distance and
-- descent, not with time, so the check counts kilometres. No maker gives a
-- distance; 500 km is our own estimate, short enough for wet riding and
-- resin pads. A check is a pad_check service, with a pad_thickness
-- measurement where the user measures; checked by eye it can be deferred.
INSERT INTO service_rule_template
    (key, component_type, kind, interval_distance, source_url, position)
VALUES
    ('pads_check', 'pads', 'pad_check', 500000,
     'https://support.sram.com/hc/en-us/articles/5927458875931-When-should-my-SRAM-brake-pads-be-replaced-', 1);
