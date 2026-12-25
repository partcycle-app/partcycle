-- Before the first service of its kind, a rule counts everything its part has
-- been through: from its first mount on, with what it had ridden before. Only
-- where the user gives a date does it count from starts_at. The version online
-- still reads starts_at, so it stays NOT NULL.
ALTER TABLE service_rule
    ADD COLUMN from_start boolean NOT NULL DEFAULT false;

-- Rules nobody gave a date: they started when they were created, or in the
-- setup guide and with a new part when the part was mounted.
UPDATE service_rule r
SET from_start = true
WHERE r.starts_at BETWEEN r.created_at - interval '1 minute' AND r.created_at + interval '1 minute'
   OR r.starts_at = (SELECT min(m.mounted_at) FROM mount m WHERE m.child_id = r.component_id);
