-- When each of `parts` was on which bike, through any number of levels
-- (cassette -> rear wheel -> bike). The only place that knows how mounts add
-- up: whatever counts rides or asks where a part was reads this.
--
-- A part's own mount is walked up to the bike, and only the time that all
-- mounts on the way have in common is left. A bike is on itself, always.
-- Parts in stock have no rows.
CREATE FUNCTION part_on_bike(parts uuid[])
RETURNS TABLE (component_id uuid, bike_id uuid, during tstzrange)
LANGUAGE sql STABLE
AS $$
    WITH RECURSIVE path (part, ancestor, during) AS (
        SELECT DISTINCT p.id, p.id, tstzrange(NULL, NULL)
        FROM unnest(parts) AS p (id)
      UNION ALL
        SELECT p.part, m.parent_id, p.during * tstzrange(m.mounted_at, m.unmounted_at)
        FROM path p
        JOIN mount m ON m.child_id = p.ancestor
        WHERE p.during && tstzrange(m.mounted_at, m.unmounted_at)
    ) CYCLE ancestor SET is_cycle USING visited
    SELECT p.part, p.ancestor, p.during
    FROM path p
    JOIN component c ON c.id = p.ancestor AND c.type = 'bike'
    WHERE NOT p.is_cycle
$$;

-- Mounts whose part was on the same bike right before, in a place nobody
-- entered: `id` is that earlier mount, without a slot. Nothing happened to the
-- part between the two, so they are one to the user, since `since`. If the
-- part came from another bike, it did move, and there is no row.
CREATE VIEW earlier_mount AS
SELECT m.id AS mount_id, e.id, e.parent_id AS bike_id, e.mounted_at AS since
FROM mount m
JOIN mount e ON e.child_id = m.child_id AND e.unmounted_at = m.mounted_at
WHERE e.slot IS NULL
  AND NOT EXISTS (
      SELECT 1 FROM part_on_bike(ARRAY[m.child_id]) b
      WHERE b.during @> m.mounted_at AND b.bike_id <> e.parent_id);
