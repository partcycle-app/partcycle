-- Sometimes it is known on which bike a part was, but not on what there: the
-- cassette is older than the wheel it is on, and nobody entered the wheel
-- before. Such a time is an ended mount directly on the bike without a slot.
-- What is mounted now always has its place.
ALTER TABLE mount
    ALTER COLUMN slot DROP NOT NULL,
    ADD CONSTRAINT mount_open_has_slot CHECK (slot IS NOT NULL OR unmounted_at IS NOT NULL);
