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
CREATE TEMPORARY TABLE moved ON COMMIT DROP AS
WITH times AS (
    SELECT w.id, w.user_id, w.child_id, f.parent_id,
           CASE WHEN w.before_parent AND w.mounted_at < f.mounted_at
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
