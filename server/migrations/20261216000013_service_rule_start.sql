-- A service rule counts from the latest service of its kind on the component.
-- Before the first one, it counts from starts_at (by default when the rule
-- was created).
ALTER TABLE service_rule
    ADD COLUMN starts_at timestamptz NOT NULL DEFAULT now();
