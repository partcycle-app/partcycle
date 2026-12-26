-- When each of `parts` was on which bike, through any number of levels
-- (cassette -> rear wheel -> bike). The only place that knows how mounts add
-- up: whatever counts rides or asks where a part was reads this.
--
-- A part's own mount is walked up to the bike, and only the time that all
-- mounts on the way have in common is left. A part mounted with
-- `before_parent` was on the bike before the one it hangs on, so further up
-- the first mount of each part has no beginning for it. A bike is on itself,
-- always. Parts in stock have no rows.
CREATE FUNCTION part_on_bike(parts uuid[])
RETURNS TABLE (component_id uuid, bike_id uuid, during tstzrange)
LANGUAGE sql STABLE
AS $$
    WITH RECURSIVE path (part, ancestor, during, before_parent) AS (
        SELECT DISTINCT p.id, p.id, tstzrange(NULL, NULL), false
        FROM unnest(parts) AS p (id)
      UNION ALL
        SELECT p.part, m.parent_id, p.during * hung.during, p.before_parent OR m.before_parent
        FROM path p
        JOIN mount m ON m.child_id = p.ancestor
        CROSS JOIN LATERAL (
            SELECT tstzrange(
                CASE WHEN NOT p.before_parent OR EXISTS (
                    SELECT 1 FROM mount e
                    WHERE e.child_id = m.child_id AND e.mounted_at < m.mounted_at
                ) THEN m.mounted_at END,
                m.unmounted_at) AS during
        ) hung
        WHERE p.during && hung.during
    ) CYCLE ancestor SET is_cycle USING visited
    SELECT p.part, p.ancestor, p.during
    FROM path p
    JOIN component c ON c.id = p.ancestor AND c.type = 'bike'
    WHERE NOT p.is_cycle
$$;
