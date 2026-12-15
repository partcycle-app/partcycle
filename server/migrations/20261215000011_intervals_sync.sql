-- Reading rides from Intervals.icu: settings and state of the sync per
-- connection, which gear went where, and what the user threw away.

ALTER TABLE intervals_connection
    -- 'setup': linked, waiting for the user to map the gear and pick how
    -- far back to import. 'active': synced in the background.
    ADD COLUMN status text NOT NULL DEFAULT 'setup' CHECK (status IN ('setup', 'active')),
    -- First day to import (the athlete's local date); NULL: everything.
    ADD COLUMN history_from date,
    -- Bike for rides without gear in Intervals; NULL: leave them unassigned.
    ADD COLUMN without_gear_bike_id uuid REFERENCES component (id) ON DELETE SET NULL,
    -- The athlete's gear as last read, for the mapping screen.
    ADD COLUMN gear jsonb NOT NULL DEFAULT '[]',
    -- When the last sync started that went through; the next one reads
    -- from a little before it.
    ADD COLUMN synced_at timestamptz,
    -- Why the last sync failed for good, e.g. 'unauthorized' (relink).
    ADD COLUMN sync_error text;

-- The gear an imported ride had at its source, so mapping that gear later
-- (or to another bike) can move the ride along. Gear ids only, no names.
ALTER TABLE activity ADD COLUMN source_gear_id text;
ALTER TABLE activity_conflict ADD COLUMN source_gear_id text;

-- Where the source got the ride and the recording device, e.g.
-- 'GARMIN_CONNECT' and 'Edge 1050'. Intervals' API terms ask to keep this
-- attribution (Garmin's in particular).
ALTER TABLE activity ADD COLUMN origin text, ADD COLUMN device_name text;
ALTER TABLE activity_conflict ADD COLUMN origin text, ADD COLUMN device_name text;

CREATE INDEX activity_source_gear_idx ON activity (user_id, source, source_gear_id)
    WHERE source_gear_id IS NOT NULL;

-- Rides Intervals has but will not pass on (synced from Strava): only their
-- ids, so the app can say how many are missing and why.
CREATE TABLE intervals_withheld (
    user_id      uuid NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    activity_id  text NOT NULL,
    -- Intervals' upstream source, e.g. 'STRAVA'.
    source       text,
    started_on   date,
    PRIMARY KEY (user_id, activity_id)
);

-- Intervals rides the user deleted or whose conflict they dropped: the sync
-- reads overlapping windows and must not bring them back.
CREATE TABLE intervals_dismissed (
    user_id      uuid        NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    activity_id  text        NOT NULL,
    dismissed_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, activity_id)
);
