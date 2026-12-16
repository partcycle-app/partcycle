-- The cycle a rule was last reminded in, as its counted_from at that time
-- (the latest service of its kind, or starts_at). A rule is reminded once
-- per cycle: again only after a service started a new one and it became due
-- again. Changing its intervals clears it.
ALTER TABLE service_rule
    ADD COLUMN reminded_from timestamptz;
