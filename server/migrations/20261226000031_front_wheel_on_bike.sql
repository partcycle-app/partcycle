-- The front wheel hangs on the bike again, not in the fork (Markus,
-- 2026-12-26): it stays when the fork is swapped, so only what really moves
-- together is nested. The version online reads slots and paths from here and
-- works with both.

UPDATE slot SET position = position + 1 WHERE parent_type = 'bike' AND position > 1;
INSERT INTO slot (parent_type, key, child_type, position, interface_kinds)
SELECT 'bike', key, child_type, 2, interface_kinds
FROM slot WHERE parent_type = 'fork' AND key = 'front_wheel';
DELETE FROM slot WHERE parent_type = 'fork' AND key = 'front_wheel';

UPDATE catalog_build_part SET path = substr(path, length('fork/') + 1)
WHERE path LIKE 'fork/front\_wheel%';

-- Each time a wheel was in a fork while that was on a bike becomes a mount on
-- the bike. A wheel in a fork in stock goes to stock itself.
--
-- Parts added together with the one they hang on come from the setup guide,
-- which asks since when each part is on the bike. So a wheel with an earlier
-- day than its fork was on the bike before it.
CREATE TEMPORARY TABLE moved ON COMMIT DROP AS
WITH times AS (
    SELECT w.id, w.user_id, w.child_id, f.parent_id,
           CASE WHEN wheel.created_at = fork.created_at AND w.mounted_at < f.mounted_at
                     AND NOT EXISTS (SELECT 1 FROM mount e
                                     WHERE e.child_id = f.child_id AND e.mounted_at < f.mounted_at)
                -- Older than the fork, but not from before the fork that was
                -- there earlier came off: that one had a wheel of its own.
                THEN GREATEST(w.mounted_at, (
                    SELECT max(o.unmounted_at) FROM mount o
                    WHERE o.parent_id = f.parent_id AND o.slot = f.slot
                      AND o.unmounted_at <= f.mounted_at))
                ELSE GREATEST(w.mounted_at, f.mounted_at)
           END AS mounted_at,
           LEAST(w.unmounted_at, f.unmounted_at) AS unmounted_at
    FROM mount w
    JOIN mount f ON f.child_id = w.parent_id AND f.slot = 'fork'
    JOIN component wheel ON wheel.id = w.child_id
    JOIN component fork ON fork.id = w.parent_id
    WHERE w.slot = 'front_wheel'
      AND tstzrange(w.mounted_at, w.unmounted_at) && tstzrange(f.mounted_at, f.unmounted_at)
)
SELECT CASE WHEN row_number() OVER (PARTITION BY id ORDER BY mounted_at DESC) = 1
            THEN id ELSE uuidv7() END AS id,
       user_id, child_id, parent_id, mounted_at, unmounted_at
FROM times;

DELETE FROM mount m USING component p
WHERE p.id = m.parent_id AND p.type = 'fork' AND m.slot = 'front_wheel';

INSERT INTO mount (id, user_id, child_id, parent_id, slot, mounted_at, unmounted_at)
SELECT id, user_id, child_id, parent_id, 'front_wheel', mounted_at, unmounted_at
FROM moved;

-- The same for the parts on a wheel: with an earlier day than the wheel they
-- were on the bike before it. That time becomes a mount of its own, directly on
-- the bike and without a slot, as nobody entered what they hung on.
CREATE TEMPORARY TABLE older ON COMMIT DROP AS
SELECT m.id, m.user_id, m.child_id, wheel_on.bike_id, m.mounted_at AS since, wheel_on.since AS until
FROM mount m
JOIN component child ON child.id = m.child_id
JOIN component parent ON parent.id = m.parent_id AND parent.created_at = child.created_at
CROSS JOIN LATERAL (
    SELECT b.bike_id, lower(b.during) AS since
    FROM part_on_bike(ARRAY[m.parent_id]) b ORDER BY b.during LIMIT 1
) wheel_on
WHERE parent.type <> 'bike' AND m.mounted_at < wheel_on.since
  AND (m.unmounted_at IS NULL OR m.unmounted_at > wheel_on.since);

UPDATE mount m SET mounted_at = o.until FROM older o WHERE m.id = o.id;
INSERT INTO mount (user_id, child_id, parent_id, mounted_at, unmounted_at)
SELECT user_id, child_id, bike_id, since, until FROM older;
