-- How a chain was when it was waxed again. The answer is about the waxing
-- before this one: together with the product of that one and what was ridden
-- since, it is the data to refine waxing intervals later. Optional; without
-- an answer condition_before is NULL.
ALTER TABLE service_event
    ADD COLUMN condition_before text
        CHECK (condition_before IN ('still_smooth', 'getting_dry', 'noisy')),
    ADD COLUMN wet_before boolean NOT NULL DEFAULT false;

-- "Sounds dry": the user heard the chain between two waxings. The rule is due
-- from then on, whatever its interval says, until the next service of its
-- kind. Like a deferral it belongs to the component and service kind, not to
-- the rule, and keeps the usage seen at that point.
CREATE TABLE dry_note (
    id                uuid        PRIMARY KEY DEFAULT uuidv7(),
    component_id      uuid        NOT NULL REFERENCES component (id) ON DELETE CASCADE,
    kind              text        NOT NULL REFERENCES service_kind (key),
    noted_at          timestamptz NOT NULL,
    -- Usage since the cycle started.
    used_distance     bigint      NOT NULL CHECK (used_distance >= 0),
    used_moving_time  bigint      NOT NULL CHECK (used_moving_time >= 0),
    created_at        timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX dry_note_component_idx ON dry_note (component_id, kind, noted_at);
