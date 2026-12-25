-- A part can be older than the one it hangs on: the front wheel stays when
-- the fork is renewed. `before_parent` says that it was on the bike before,
-- on a predecessor that nobody entered. Then the rides before its parent was
-- first mounted count for it, too.
ALTER TABLE mount ADD COLUMN before_parent boolean NOT NULL DEFAULT false;

-- Parts added together with the one they hang on come from the setup guide,
-- which asks since when each part is on the bike.
UPDATE mount m SET before_parent = true
FROM component child, component parent
WHERE child.id = m.child_id AND parent.id = m.parent_id
  AND parent.type <> 'bike' AND child.created_at = parent.created_at;
