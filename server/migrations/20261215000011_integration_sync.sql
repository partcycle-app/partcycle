-- Reading rides from linked accounts: settings and state of the sync per
-- link, which gear went where, and what the user threw away.

ALTER TABLE integration
    -- 'setup': linked, waiting for the user to map the gear and pick how
    -- far back to import. 'active': synced in the background.
    ADD COLUMN status text NOT NULL DEFAULT 'setup' CHECK (status IN ('setup', 'active')),
    -- First day to import (the user's local date); NULL: everything.
    ADD COLUMN history_from date,
    -- Bike for rides without gear at the provider; NULL: leave them unassigned.
    ADD COLUMN without_gear_bike_id uuid,
    ADD CONSTRAINT integration_without_gear_bike_fkey
        FOREIGN KEY (without_gear_bike_id, user_id) REFERENCES component (id, user_id)
        ON DELETE SET NULL (without_gear_bike_id),
    -- The account's bikes as last read, for the mapping screen.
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

-- Rides a provider has but will not pass on (Intervals: those synced from
-- Strava): only their ids, so the app can say how many are missing and why.
CREATE TABLE integration_withheld (
    user_id      uuid NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    provider     text NOT NULL,
    external_id  text NOT NULL,
    -- Where the provider got it, e.g. 'STRAVA'.
    origin       text,
    started_on   date,
    PRIMARY KEY (user_id, provider, external_id)
);

-- Rides from a provider that the user deleted or whose conflict they
-- dropped: the sync reads overlapping windows and must not bring them back.
CREATE TABLE integration_dismissed (
    user_id      uuid        NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    provider     text        NOT NULL,
    external_id  text        NOT NULL,
    dismissed_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, provider, external_id)
);
